from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict


@dataclass
class SkillDefinition:
    name: str
    description: str
    root: Path
    manifest: Dict[str, Any] = field(default_factory=dict)
    instructions_path: Path = field(default_factory=Path)

    def public_metadata(self) -> Dict[str, Any]:
        execution = self.manifest.get("execution") or {}
        sanitized_exec = {
            key: value
            for key, value in execution.items()
            if key not in {"env", "secrets"}
        }
        input_schema = self.manifest.get("input_schema") or {"type": "object", "properties": {}}
        return {
            "name": self.name,
            "description": self.description,
            "input_schema": input_schema,
            "output_schema": self.manifest.get("output_schema"),
            "execution": sanitized_exec,
        }
