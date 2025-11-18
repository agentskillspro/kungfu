from __future__ import annotations

import json
import uuid
from dataclasses import dataclass
from typing import Any, Dict, List, Optional, Sequence

from .service import SkillMetadata, SkillsServiceClient


@dataclass
class _ChatNamespace:
    parent: "OpenSkillsClient"

    def __post_init__(self) -> None:
        self.completions = _ChatCompletions(self.parent)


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
    ) -> None:
        self.base_client = base_client
        self.skills_service = SkillsServiceClient(skills_service_url)
        self.session_id = session_id or str(uuid.uuid4())
        self.chat = _ChatNamespace(self)
        self._skills: List[SkillMetadata] = []
        if preload:
            self.reload_skills()

    # Public API -------------------------------------------------------------
    def reload_skills(self) -> None:
        self._skills = self.skills_service.list_skills()

    # Internals --------------------------------------------------------------
    def _chat_completions_create(self, **kwargs: Any):
        if "messages" not in kwargs:
            raise ValueError("messages are required for chat completions")
        req = dict(kwargs)
        skill_session = req.pop("skill_session", None)
        messages = list(req["messages"])
        req.setdefault("tool_choice", "auto")
        req["tools"] = self._merge_tools(req.get("tools"))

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
                result = self.skills_service.execute(
                    tool_name,
                    args,
                    session_ctx=skill_session or {"session_id": self.session_id},
                )
                tool_messages.append(
                    {
                        "role": "tool",
                        "tool_call_id": self._extract_tool_id(call),
                        "content": json.dumps(result.get("output")),
                    }
                )
            messages.extend(tool_messages)
            req["messages"] = messages

    # Helpers ----------------------------------------------------------------
    def _merge_tools(self, existing: Optional[Sequence[Dict[str, Any]]]) -> List[Dict[str, Any]]:
        tools = list(existing or [])
        skill_tools = [skill.to_tool() for skill in self._skills]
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
