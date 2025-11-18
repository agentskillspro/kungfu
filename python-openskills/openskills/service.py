from __future__ import annotations

import json
from dataclasses import dataclass
from typing import Any, Dict, List, Optional

import requests


@dataclass
class SkillMetadata:
    name: str
    description: str
    input_schema: Dict[str, Any]

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> "SkillMetadata":
        schema = data.get("input_schema") or {"type": "object", "properties": {}}
        return cls(
            name=data["name"],
            description=data.get("description", ""),
            input_schema=schema,
        )

    def to_tool(self) -> Dict[str, Any]:
        return {
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.input_schema,
            },
        }


class SkillsServiceClient:
    def __init__(self, base_url: str, session: Optional[requests.Session] = None) -> None:
        self.base_url = base_url.rstrip("/")
        self.session = session or requests.Session()

    # Skill metadata ---------------------------------------------------------
    def list_skills(self) -> List[SkillMetadata]:
        resp = self.session.get(f"{self.base_url}/v1/skills", timeout=10)
        resp.raise_for_status()
        payload = resp.json()
        return [SkillMetadata.from_dict(item) for item in payload.get("skills", [])]

    # Execution helpers ------------------------------------------------------
    def execute(self, skill_name: str, arguments: Dict[str, Any], session_ctx: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
        resp = self.session.post(
            f"{self.base_url}/v1/skills/execute",
            json={
                "skill_name": skill_name,
                "arguments": arguments,
                "session": session_ctx or {},
            },
            timeout=30,
        )
        resp.raise_for_status()
        return resp.json()

    def read_content(self, skill_name: str, path: str) -> Dict[str, Any]:
        resp = self.session.get(
            f"{self.base_url}/v1/skills/content",
            params={"skill": skill_name, "path": path},
            timeout=10,
        )
        resp.raise_for_status()
        return resp.json()

    def execute_script(
        self,
        skill_name: str,
        script: str,
        argv: Optional[List[str]] = None,
        env: Optional[Dict[str, str]] = None,
        stdin: Optional[str] = None,
    ) -> Dict[str, Any]:
        resp = self.session.post(
            f"{self.base_url}/v1/skills/execute-script",
            json={
                "skill_name": skill_name,
                "script": script,
                "argv": argv or [],
                "env": env or {},
                "stdin": stdin,
            },
            timeout=30,
        )
        resp.raise_for_status()
        return resp.json()
