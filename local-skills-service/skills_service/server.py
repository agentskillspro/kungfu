from __future__ import annotations

import json
import logging
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Dict, Optional
from urllib.parse import parse_qs, urlparse

from .registry import SkillRegistry

LOGGER = logging.getLogger("skills_service")


class SkillsHTTPRequestHandler(BaseHTTPRequestHandler):
    registry: SkillRegistry | None = None

    def log_message(self, format: str, *args: Any) -> None:  # noqa: A003 - BaseHTTPRequestHandler API
        LOGGER.info("%s - %s", self.address_string(), format % args)

    # Helpers -----------------------------------------------------------------
    def _send_json(self, status: int, payload: Dict[str, Any]) -> None:
        body = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _parse_json(self) -> Optional[Dict[str, Any]]:
        length = int(self.headers.get("Content-Length", 0))
        if length == 0:
            return None
        data = self.rfile.read(length)
        if not data:
            return None
        return json.loads(data.decode("utf-8"))

    # Routing -----------------------------------------------------------------
    def do_GET(self) -> None:  # noqa: N802 - stdlib signature
        parsed = urlparse(self.path)
        if parsed.path == "/healthz":
            self._send_json(HTTPStatus.OK, {"ok": True})
            return
        if parsed.path == "/v1/skills":
            payload = {"skills": self.registry.list_skills() if self.registry else []}
            self._send_json(HTTPStatus.OK, payload)
            return
        if parsed.path == "/v1/skills/content":
            self._handle_content(parsed)
            return
        if parsed.path == "/v1/skills/reload":
            if self.registry:
                self.registry.reload()
            self._send_json(HTTPStatus.OK, {"reloaded": True})
            return
        self._send_json(HTTPStatus.NOT_FOUND, {"error": "Not found"})

    def do_POST(self) -> None:  # noqa: N802 - stdlib signature
        parsed = urlparse(self.path)
        if parsed.path == "/v1/skills/execute":
            self._handle_execute()
            return
        if parsed.path == "/v1/skills/execute-script":
            self._handle_execute_script()
            return
        if parsed.path == "/v1/skills/validate":
            self._handle_validate()
            return
        self._send_json(HTTPStatus.NOT_FOUND, {"error": "Not found"})

    # Handlers ----------------------------------------------------------------
    def _handle_content(self, parsed_url) -> None:
        if not self.registry:
            self._send_json(HTTPStatus.SERVICE_UNAVAILABLE, {"error": "Registry missing"})
            return
        params = parse_qs(parsed_url.query)
        skill = params.get("skill", [None])[0]
        path = params.get("path", [None])[0]
        range_raw = params.get("range", [None])[0]
        try:
            byte_range = self._parse_range(range_raw)
        except ValueError as exc:
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": str(exc)})
            return
        if not skill or not path:
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": "skill and path are required"})
            return
        try:
            data = self.registry.read_content(skill, path, byte_range=byte_range)
            self._send_json(HTTPStatus.OK, data)
        except FileNotFoundError as exc:
            self._send_json(HTTPStatus.NOT_FOUND, {"error": str(exc)})
        except Exception as exc:  # noqa: BLE001 - surface error upstream
            LOGGER.exception("content error")
            self._send_json(HTTPStatus.INTERNAL_SERVER_ERROR, {"error": str(exc)})

    def _handle_execute(self) -> None:
        body = self._parse_json() or {}
        skill_name = body.get("skill_name")
        arguments = body.get("arguments") or {}
        session = body.get("session") or {}
        if not skill_name:
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": "skill_name is required"})
            return
        if not self.registry:
            self._send_json(HTTPStatus.SERVICE_UNAVAILABLE, {"error": "Registry missing"})
            return
        try:
            result = self.registry.execute_skill(skill_name, arguments, session)
            self._send_json(HTTPStatus.OK, result)
        except FileNotFoundError as exc:
            self._send_json(HTTPStatus.NOT_FOUND, {"error": str(exc)})
        except ValueError as exc:
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": str(exc)})
        except Exception as exc:  # noqa: BLE001
            LOGGER.exception("execute error")
            self._send_json(HTTPStatus.INTERNAL_SERVER_ERROR, {"error": str(exc)})

    def _handle_execute_script(self) -> None:
        body = self._parse_json() or {}
        skill_name = body.get("skill_name")
        script = body.get("script")
        argv = body.get("argv") or []
        env = body.get("env") or {}
        stdin = body.get("stdin")
        timeout_ms = body.get("timeout_ms")
        if not (skill_name and script):
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": "skill_name and script are required"})
            return
        if not self.registry:
            self._send_json(HTTPStatus.SERVICE_UNAVAILABLE, {"error": "Registry missing"})
            return
        try:
            result = self.registry.execute_script(skill_name, script, argv, env, stdin, timeout_ms)
            self._send_json(HTTPStatus.OK, result)
        except FileNotFoundError as exc:
            self._send_json(HTTPStatus.NOT_FOUND, {"error": str(exc)})
        except ValueError as exc:
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": str(exc)})
        except Exception as exc:  # noqa: BLE001
            LOGGER.exception("execute-script error")
            self._send_json(HTTPStatus.INTERNAL_SERVER_ERROR, {"error": str(exc)})

    def _handle_validate(self) -> None:
        body = self._parse_json() or {}
        path = body.get("path")
        if not path:
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": "path is required"})
            return
        skill_dir = (self.registry.skills_dir / path).resolve() if self.registry else None
        if not skill_dir:
            self._send_json(HTTPStatus.SERVICE_UNAVAILABLE, {"error": "Registry missing"})
            return
        try:
            report = self.registry.validate_skill(skill_dir)
            self._send_json(HTTPStatus.OK, report)
        except Exception as exc:  # noqa: BLE001
            LOGGER.exception("validate error")
            self._send_json(HTTPStatus.BAD_REQUEST, {"error": str(exc)})

    @staticmethod
    def _parse_range(raw_value: Optional[str]) -> Optional[tuple[int | None, int | None]]:
        if raw_value is None:
            return None
        if ":" not in raw_value:
            raise ValueError("range must follow 'start:end' format")
        start_str, end_str = raw_value.split(":", 1)
        start = int(start_str) if start_str else None
        end = int(end_str) if end_str else None
        if start is None and end is None:
            return None
        return (start, end)


def run_server(skills_dir: str | None = None, host: str = "127.0.0.1", port: int = 8400) -> None:
    registry = SkillRegistry(skills_dir or "skills")
    SkillsHTTPRequestHandler.registry = registry
    server = ThreadingHTTPServer((host, port), SkillsHTTPRequestHandler)
    LOGGER.info("Listening on %s:%s (skills dir: %s)", host, port, registry.skills_dir)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        LOGGER.info("Shutting down")
    finally:
        server.server_close()
