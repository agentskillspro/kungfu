from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from jsonschema import Draft7Validator

from .executor import build_stdin_payload, run_process
from .skill import SkillDefinition
from .utils import ensure_within, load_json, parse_frontmatter


class SkillRegistry:
    """Loads skill directories and executes their defined actions."""

    def __init__(self, skills_dir: Path | str):
        self.skills_dir = Path(skills_dir).expanduser().resolve()
        self._skills: Dict[str, SkillDefinition] = {}
        self.reload()

    def reload(self) -> None:
        self._skills.clear()
        if not self.skills_dir.exists():
            self.skills_dir.mkdir(parents=True, exist_ok=True)
        for child in sorted(self.skills_dir.iterdir()):
            if not child.is_dir():
                continue
            skill = self._load_skill(child)
            if skill:
                self._skills[skill.name] = skill

    def _load_skill(self, skill_dir: Path) -> Optional[SkillDefinition]:
        skill_md = skill_dir / "SKILL.md"
        if not skill_md.exists():
            return None
        metadata, _ = parse_frontmatter(skill_md)
        name = metadata.get("name") or skill_dir.name
        description = metadata.get("description") or ""
        manifest = load_json(skill_dir / "skill.json")
        return SkillDefinition(
            name=name,
            description=description,
            root=skill_dir,
            manifest=manifest,
            instructions_path=skill_md,
        )

    def list_skills(self) -> List[Dict[str, object]]:
        return [skill.public_metadata() for skill in self._skills.values()]

    def get_skill(self, name: str) -> SkillDefinition:
        try:
            return self._skills[name]
        except KeyError as exc:
            raise KeyError(f"Unknown skill: {name}") from exc

    def read_content(self, name: str, rel_path: str, byte_range: Optional[Tuple[int, int]] = None) -> Dict[str, object]:
        skill = self.get_skill(name)
        target = ensure_within(skill.root, skill.root / rel_path)
        raw = target.read_bytes()
        start, end = self._resolve_range(byte_range, len(raw))
        data = raw[start:end].decode("utf-8", errors="replace")
        checksum = hashlib.sha256(raw).hexdigest()
        return {
            "path": rel_path,
            "content": data,
            "size": len(raw),
            "range": {"start": start, "end": end},
            "checksum": checksum,
        }

    def execute_skill(self, name: str, arguments: Dict, session: Optional[Dict]) -> Dict[str, object]:
        skill = self.get_skill(name)
        payload = arguments or {}
        self._validate_schema(skill.manifest.get("input_schema"), payload, f"{name} input")
        execution = skill.manifest.get("execution") if skill.manifest else None
        if not execution:
            raise ValueError(f"Skill '{name}' does not declare an execution block in skill.json")
        command = execution.get("command")
        if not isinstance(command, list) or not command:
            raise ValueError(f"Skill '{name}' execution.command must be a non-empty list")
        timeout_ms = execution.get("timeout_ms")
        env = execution.get("env") or {}
        stdin_text = build_stdin_payload(payload, session or {})
        result = run_process(command, cwd=skill.root, env=env, stdin_text=stdin_text, timeout_ms=timeout_ms)
        output_payload = self._decode_output(result.stdout, skill.manifest.get("output_schema"), skill.name)
        self._validate_schema(skill.manifest.get("output_schema"), output_payload, f"{name} output")
        return {
            "status": result.status,
            "output": output_payload,
            "stdout": result.stdout,
            "stderr": result.stderr,
            "exit_code": result.exit_code,
            "duration_ms": result.duration_ms,
            "metadata": {"duration_ms": result.duration_ms},
        }

    def execute_script(
        self,
        name: str,
        script_path: str,
        argv: Optional[List[str]] = None,
        env: Optional[Dict[str, str]] = None,
        stdin: Optional[str] = None,
        timeout_ms: Optional[int] = None,
    ) -> Dict[str, object]:
        skill = self.get_skill(name)
        target = ensure_within(skill.root, skill.root / script_path)
        if not target.exists():
            raise FileNotFoundError(f"Script '{script_path}' not found in skill '{name}'")
        command = [target.as_posix(), *(argv or [])]
        result = run_process(command, cwd=skill.root, env=env, stdin_text=stdin, timeout_ms=timeout_ms)
        return result.to_dict()

    def validate_skill(self, skill_dir: Path) -> Dict[str, object]:
        if not skill_dir.exists():
            raise FileNotFoundError(f"{skill_dir} not found")
        skill_md = skill_dir / "SKILL.md"
        if not skill_md.exists():
            raise FileNotFoundError("SKILL.md missing")
        metadata, body = parse_frontmatter(skill_md)
        issues: List[str] = []
        for key in ("name", "description"):
            if not metadata.get(key):
                issues.append(f"Missing {key} in frontmatter")
        if len(body.splitlines()) > 1000:
            issues.append("SKILL.md body exceeds 1000 lines")
        return {"issues": issues, "metadata": metadata}

    @staticmethod
    def _decode_output(stdout: str, output_schema: Optional[Dict[str, Any]], skill_name: str) -> Any:
        if not stdout:
            return {}
        if not output_schema:
            try:
                return json.loads(stdout)
            except json.JSONDecodeError:
                return stdout
        try:
            return json.loads(stdout)
        except json.JSONDecodeError as exc:
            raise ValueError(f"Skill '{skill_name}' declared output_schema but did not emit valid JSON") from exc

    @staticmethod
    def _validate_schema(schema: Optional[Dict[str, Any]], payload: Any, label: str) -> None:
        if not schema:
            return
        validator = Draft7Validator(schema)
        errors = sorted(validator.iter_errors(payload), key=lambda err: list(err.path))
        if errors:
            message = "; ".join(error.message for error in errors)
            raise ValueError(f"{label} failed schema validation: {message}")

    @staticmethod
    def _resolve_range(byte_range: Optional[Tuple[Optional[int], Optional[int]]], size: int) -> Tuple[int, int]:
        if not byte_range:
            return 0, size
        start, end = byte_range
        start_val = max(0, start or 0)
        if end is None:
            end_val = size
        else:
            end_val = max(start_val, min(size, end))
        return start_val, end_val
