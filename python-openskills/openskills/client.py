from __future__ import annotations

import json
import uuid
from dataclasses import dataclass
import logging
from typing import Any, Callable, Dict, Iterable, Iterator, List, Optional, Sequence, Set

from jsonschema import Draft7Validator

from .service import SkillMetadata, SkillsServiceClient


@dataclass
class _ChatNamespace:
    parent: "OpenSkillsClient"

    def __post_init__(self) -> None:
        self.completions = _ChatCompletions(self.parent)


@dataclass
class _ResponsesNamespace:
    parent: "OpenSkillsClient"

    def create(self, **kwargs: Any):
        return self.parent._responses_create(**kwargs)


class _ChatCompletions:
    def __init__(self, parent: "OpenSkillsClient") -> None:
        self.parent = parent

    def create(self, **kwargs: Any):
        return self.parent._chat_completions_create(**kwargs)


class OpenSkillsClient:
    """Wraps an OpenAI-compatible client to add Claude-style skills."""

    def __init__(
        self,
        base_client: Any,
        skills_service_url: str,
        *,
        session_id: Optional[str] = None,
        preload: bool = True,
        allowed_skills: Optional[Sequence[str]] = None,
        blocked_skills: Optional[Sequence[str]] = None,
        on_skill_call: Optional[Callable[[Dict[str, Any]], None]] = None,
        on_skill_result: Optional[Callable[[Dict[str, Any]], None]] = None,
        logger: Optional[logging.Logger] = None,
    ) -> None:
        self.base_client = base_client
        self.skills_service = SkillsServiceClient(skills_service_url)
        self.session_id = session_id or str(uuid.uuid4())
        self.chat = _ChatNamespace(self)
        self.responses = _ResponsesNamespace(self)
        self._skills: List[SkillMetadata] = []
        self._skill_index: Dict[str, SkillMetadata] = {}
        self._allowed_skills: Optional[Set[str]] = set(map(str, allowed_skills)) if allowed_skills else None
        self._blocked_skills: Set[str] = set(map(str, blocked_skills)) if blocked_skills else set()
        self._on_skill_call = on_skill_call
        self._on_skill_result = on_skill_result
        self._logger = logger or logging.getLogger(__name__)
        if preload:
            self.reload_skills()

    # Public API -------------------------------------------------------------
    def reload_skills(self) -> None:
        self._skills = self.skills_service.list_skills()
        self._skill_index = {item.name: item for item in self._skills}

    # Internals --------------------------------------------------------------
    def _chat_completions_create(self, **kwargs: Any):
        if "messages" not in kwargs:
            raise ValueError("messages are required for chat completions")
        req = dict(kwargs)
        skill_session = req.pop("skill_session", None)
        messages = list(req["messages"])
        self._inject_tools(req)
        session_ctx = self._resolve_session(skill_session)

        if req.get("stream"):
            return self._chat_stream(req, session_ctx, messages)

        while True:
            response = self.base_client.chat.completions.create(**req)
            assistant_msg = self._extract_message(response)
            tool_calls = self._extract_tool_calls(assistant_msg)
            messages.append(self._message_to_dict(assistant_msg))
            if not tool_calls:
                return response

            tool_messages = []
            for call in tool_calls:
                tool_name = self._extract_tool_name(call)
                args = self._extract_arguments(call)
                payload = self._dispatch_tool_call(tool_name, args, session_ctx=session_ctx)
                tool_messages.append(
                    {
                        "role": "tool",
                        "tool_call_id": self._extract_tool_id(call),
                        "content": self._format_tool_content(payload),
                    }
                )
            messages.extend(tool_messages)
            req["messages"] = messages

    def _responses_create(self, **kwargs: Any):
        req = dict(kwargs)
        skill_session = req.pop("skill_session", None)
        self._inject_tools(req)
        session_ctx = self._resolve_session(skill_session)

        if req.get("stream"):
            return self._responses_stream(req, session_ctx)

        response = self.base_client.responses.create(**req)
        while True:
            tool_calls = self._extract_required_action_calls(response)
            if not tool_calls:
                return response

            outputs = []
            for call in tool_calls:
                tool_name = self._extract_tool_name(call)
                args = self._extract_arguments(call)
                payload = self._dispatch_tool_call(tool_name, args, session_ctx=session_ctx)
                outputs.append(
                    {
                        "tool_call_id": self._extract_tool_id(call),
                        "output": self._format_tool_content(payload),
                    }
                )
            response = self.base_client.responses.submit_tool_outputs(
                response_id=self._extract_response_id(response),
                tool_outputs=outputs,
            )

    # Helpers ----------------------------------------------------------------
    def _merge_tools(self, existing: Optional[Sequence[Dict[str, Any]]]) -> List[Dict[str, Any]]:
        tools = list(existing or [])
        skill_tools = [skill.to_tool() for skill in self._skills if self._is_skill_allowed(skill.name)]
        return tools + skill_tools

    @staticmethod
    def _extract_message(response: Any) -> Any:
        # Expect OpenAI style response.
        if hasattr(response, "choices"):
            choice = response.choices[0]
            return getattr(choice, "message", choice["message"] if isinstance(choice, dict) else choice)
        if isinstance(response, dict):
            return response["choices"][0]["message"]
        raise TypeError("Unsupported response type")

    @staticmethod
    def _extract_tool_calls(message: Any) -> List[Any]:
        if message is None:
            return []
        tool_calls = None
        if hasattr(message, "tool_calls"):
            tool_calls = message.tool_calls
        elif isinstance(message, dict):
            tool_calls = message.get("tool_calls")
        return list(tool_calls or [])

    @staticmethod
    def _extract_tool_name(tool_call: Any) -> str:
        if hasattr(tool_call, "function"):
            func = tool_call.function
            return getattr(func, "name", func["name"] if isinstance(func, dict) else func)
        if isinstance(tool_call, dict):
            return tool_call.get("function", {}).get("name")
        raise ValueError("Unable to extract tool name")

    @staticmethod
    def _extract_tool_id(tool_call: Any) -> str:
        if hasattr(tool_call, "id"):
            return tool_call.id
        if isinstance(tool_call, dict):
            return tool_call.get("id", "")
        return ""

    @staticmethod
    def _extract_arguments(tool_call: Any) -> Dict[str, Any]:
        raw = None
        if hasattr(tool_call, "function"):
            func = tool_call.function
            raw = getattr(func, "arguments", None)
            if raw is None and isinstance(func, dict):
                raw = func.get("arguments")
        elif isinstance(tool_call, dict):
            raw = tool_call.get("function", {}).get("arguments")
        if not raw:
            return {}
        if isinstance(raw, dict):
            return raw
        try:
            return json.loads(raw)
        except json.JSONDecodeError:
            return {"raw": raw}

    @staticmethod
    def _message_to_dict(message: Any) -> Dict[str, Any]:
        if isinstance(message, dict):
            return message
        if hasattr(message, "model_dump"):
            return message.model_dump()
        result: Dict[str, Any] = {}
        for field in ("role", "content", "tool_calls", "function_call"):
            if hasattr(message, field):
                result[field] = getattr(message, field)
        return result

    # Extended helpers ------------------------------------------------------
    def _dispatch_tool_call(self, tool_name: str, arguments: Dict[str, Any], *, session_ctx: Dict[str, Any]) -> Any:
        if not self._is_skill_allowed(tool_name):
            raise ValueError(f"Skill '{tool_name}' is not permitted by policy")
        args = dict(arguments or {})
        action = str(args.pop("action", "")).lower()
        action_kind = self._determine_action(action, args)
        event_payload = {"skill": tool_name, "action": action_kind, "arguments": dict(arguments or {})}
        self._emit_hook(self._on_skill_call, event_payload)
        if action_kind == "read":
            path = args.get("path") or "SKILL.md"
            byte_range = args.get("range")
            content = self.skills_service.read_content(tool_name, path, byte_range=byte_range)
            payload = {"type": "content", **content}
            self._emit_hook(self._on_skill_result, {**event_payload, "result": payload})
            return payload
        if action_kind == "execute_script":
            result = self._execute_script(tool_name, args)
            self._emit_hook(self._on_skill_result, {**event_payload, "result": result})
            return result
        self._validate_arguments(tool_name, args)
        result = self.skills_service.execute(tool_name, args, session_ctx=session_ctx)
        payload = {"type": "execution", "result": result}
        self._emit_hook(self._on_skill_result, {**event_payload, "result": payload})
        return payload

    def _execute_script(self, tool_name: str, args: Dict[str, Any]) -> Dict[str, Any]:
        script = args.pop("script", None)
        if not script:
            raise ValueError("script argument is required when calling action=execute_script")
        argv_raw = args.pop("argv", None)
        env_raw = args.pop("env", None)
        stdin_raw = args.pop("stdin", None)
        timeout_ms = args.pop("timeout_ms", None)
        if stdin_raw is None and args:
            stdin_raw = json.dumps(args)
        if isinstance(stdin_raw, (dict, list)):
            stdin_text = json.dumps(stdin_raw)
        else:
            stdin_text = stdin_raw
        argv_candidates: List[Any] = []
        if isinstance(argv_raw, list):
            argv_candidates = argv_raw
        elif isinstance(argv_raw, tuple):
            argv_candidates = list(argv_raw)
        elif isinstance(argv_raw, str):
            argv_candidates = [argv_raw]
        argv = [str(item) for item in argv_candidates]
        env = env_raw if isinstance(env_raw, dict) else {}
        result = self.skills_service.execute_script(
            tool_name,
            script,
            argv=argv,
            env=env,
            stdin=stdin_text,
            timeout_ms=timeout_ms,
        )
        return {"type": "script", "script": script, "result": result}

    def _is_content_request(self, action: str, args: Dict[str, Any]) -> bool:
        if action in {"read", "content"}:
            return True
        if "path" in args and set(args).issubset({"path", "range"}):
            return True
        return False

    def _is_script_request(self, action: str, args: Dict[str, Any]) -> bool:
        if action in {"execute_script", "script"}:
            return True
        return "script" in args

    def _determine_action(self, action: str, args: Dict[str, Any]) -> str:
        if self._is_content_request(action, args):
            return "read"
        if self._is_script_request(action, args):
            return "execute_script"
        return "execute"

    @staticmethod
    def _format_tool_content(payload: Any) -> str:
        if payload is None:
            return ""
        if isinstance(payload, str):
            return payload
        return json.dumps(payload)

    def _inject_tools(self, request: Dict[str, Any]) -> None:
        request.setdefault("tool_choice", "auto")
        request["tools"] = self._merge_tools(request.get("tools"))

    def _resolve_session(self, overrides: Optional[Dict[str, Any]]) -> Dict[str, Any]:
        if overrides:
            return overrides
        return {"session_id": self.session_id}

    def _extract_required_action_calls(self, response: Any) -> List[Any]:
        required = getattr(response, "required_action", None)
        if required is None and isinstance(response, dict):
            required = response.get("required_action")
        if not required:
            return []
        submit = getattr(required, "submit_tool_outputs", None)
        if submit is None and isinstance(required, dict):
            submit = required.get("submit_tool_outputs")
        if not submit:
            return []
        calls = getattr(submit, "tool_calls", None)
        if calls is None and isinstance(submit, dict):
            calls = submit.get("tool_calls")
        return list(calls or [])

    @staticmethod
    def _extract_response_id(response: Any) -> str:
        if hasattr(response, "id"):
            return response.id
        if isinstance(response, dict):
            return response.get("id", "")
        return ""

    def _validate_arguments(self, skill_name: str, arguments: Dict[str, Any]) -> None:
        metadata = self._skill_index.get(skill_name)
        schema = metadata.input_schema if metadata else None
        if not schema:
            return
        validator = Draft7Validator(schema)
        errors = sorted(validator.iter_errors(arguments), key=lambda err: list(err.path))
        if errors:
            message = "; ".join(error.message for error in errors)
            raise ValueError(f"Skill '{skill_name}' arguments failed schema validation: {message}")

    def _is_skill_allowed(self, name: str) -> bool:
        if self._allowed_skills is not None and name not in self._allowed_skills:
            return False
        if name in self._blocked_skills:
            return False
        return True

    def _emit_hook(self, handler: Optional[Callable[[Dict[str, Any]], None]], payload: Dict[str, Any]) -> None:
        if not handler:
            return
        try:
            handler(payload)
        except Exception:
            self._logger.exception("Skill hook raised an exception")

    def _chat_stream(self, req: Dict[str, Any], session_ctx: Dict[str, Any], messages: List[Dict[str, Any]]) -> Iterator[Any]:
        def iterator() -> Iterable[Any]:
            convo = list(messages)
            base_req = dict(req)
            base_req.pop("stream", None)
            while True:
                stream_req = dict(base_req)
                stream_req["messages"] = convo
                stream_req["stream"] = True
                accumulator = _ChatStreamAccumulator()
                stream = self.base_client.chat.completions.create(**stream_req)
                for chunk in stream:
                    accumulator.ingest(chunk)
                    yield chunk
                assistant_message = accumulator.build_message()
                convo.append(self._message_to_dict(assistant_message))
                tool_calls = assistant_message.get("tool_calls") or []
                if not tool_calls:
                    break
                tool_messages = []
                for call in tool_calls:
                    tool_name = self._extract_tool_name(call)
                    args = self._extract_arguments(call)
                    payload = self._dispatch_tool_call(tool_name, args, session_ctx=session_ctx)
                    tool_messages.append(
                        {
                            "role": "tool",
                            "tool_call_id": self._extract_tool_id(call),
                            "content": self._format_tool_content(payload),
                        }
                    )
                convo.extend(tool_messages)

        return iterator()

    def _responses_stream(self, req: Dict[str, Any], session_ctx: Dict[str, Any]) -> Iterator[Any]:
        def iterator() -> Iterable[Any]:
            base_req = dict(req)
            base_req.pop("stream", None)
            stream = self.base_client.responses.stream(**base_req)
            response_id: Optional[str] = None

            for event in stream:
                response_id = getattr(event, "response_id", response_id) or getattr(event, "id", response_id)
                yield event
                if getattr(event, "type", None) == "response.required_action":
                    tool_calls = self._extract_required_action_calls(getattr(event, "response", {}))
                    if not tool_calls and hasattr(event, "required_action"):
                        tool_calls = self._extract_required_action_calls(event.required_action)
                    if not tool_calls:
                        continue
                    outputs = []
                    for call in tool_calls:
                        tool_name = self._extract_tool_name(call)
                        args = self._extract_arguments(call)
                        payload = self._dispatch_tool_call(tool_name, args, session_ctx=session_ctx)
                        outputs.append(
                            {
                                "tool_call_id": self._extract_tool_id(call),
                                "output": self._format_tool_content(payload),
                            }
                        )
                    if response_id:
                        followups = self.base_client.responses.submit_tool_outputs_stream(
                            response_id=response_id,
                            tool_outputs=outputs,
                        )
                        for followup in followups:
                            yield followup

        return iterator()


class _ChatStreamAccumulator:
    def __init__(self) -> None:
        self.role: Optional[str] = None
        self.content_parts: List[str] = []
        self.tool_calls: Dict[int, Dict[str, Any]] = {}

    def ingest(self, chunk: Any) -> None:
        choice = self._extract_choice(chunk)
        if not choice:
            return
        delta = choice.get("delta") or {}
        if "role" in delta:
            self.role = delta["role"]
        self._append_content(delta)
        self._append_tool_calls(delta)

    def build_message(self) -> Dict[str, Any]:
        message: Dict[str, Any] = {"role": self.role or "assistant"}
        content = "".join(self.content_parts)
        if content:
            message["content"] = content
        calls = [self.tool_calls[idx] for idx in sorted(self.tool_calls)]
        if calls:
            message["tool_calls"] = calls
        return message

    @staticmethod
    def _extract_choice(chunk: Any) -> Optional[Dict[str, Any]]:
        data: Optional[Dict[str, Any]] = None
        if isinstance(chunk, dict):
            data = chunk
        elif hasattr(chunk, "to_dict"):
            data = chunk.to_dict()
        elif hasattr(chunk, "model_dump"):
            data = chunk.model_dump()
        if not data:
            return None
        choices = data.get("choices") or []
        if not choices:
            return None
        choice = choices[0]
        if hasattr(choice, "to_dict"):
            return choice.to_dict()
        if hasattr(choice, "model_dump"):
            return choice.model_dump()
        return choice

    def _append_content(self, delta: Dict[str, Any]) -> None:
        content = delta.get("content")
        if not content:
            return
        if isinstance(content, str):
            self.content_parts.append(content)
            return
        if isinstance(content, list):
            for item in content:
                if isinstance(item, str):
                    self.content_parts.append(item)
                elif isinstance(item, dict):
                    text = item.get("text")
                    if text:
                        self.content_parts.append(text)
        elif isinstance(content, dict):
            text = content.get("text")
            if text:
                self.content_parts.append(text)

    def _append_tool_calls(self, delta: Dict[str, Any]) -> None:
        calls = delta.get("tool_calls")
        if not calls:
            return
        for call in calls:
            idx = call.get("index", 0) if isinstance(call, dict) else 0
            buffer = self.tool_calls.setdefault(idx, {"type": "function", "id": "", "function": {"name": "", "arguments": ""}})
            if isinstance(call, dict):
                call_id = call.get("id")
                if call_id:
                    buffer["id"] = call_id
                func = call.get("function")
                if isinstance(func, dict):
                    if func.get("name"):
                        buffer["function"]["name"] = func["name"]
                    if func.get("arguments"):
                        buffer["function"]["arguments"] += func["arguments"]
