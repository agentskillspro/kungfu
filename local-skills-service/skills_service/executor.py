from __future__ import annotations

import json
import os
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Optional


@dataclass
class CommandResult:
    status: str
    stdout: str
    stderr: str
    exit_code: int
    duration_ms: int

    def to_dict(self) -> Dict[str, object]:
        return {
            "status": self.status,
            "stdout": self.stdout,
            "stderr": self.stderr,
            "exit_code": self.exit_code,
            "duration_ms": self.duration_ms,
        }


def run_process(
    command: List[str],
    cwd: Path,
    env: Optional[Dict[str, str]] = None,
    stdin_text: Optional[str] = None,
    timeout_ms: Optional[int] = None,
) -> CommandResult:
    """Execute a subprocess and capture output."""

    start = time.monotonic()
    exec_env = os.environ.copy()
    if env:
        exec_env.update(env)

    try:
        completed = subprocess.run(
            command,
            cwd=str(cwd),
            input=(stdin_text or "").encode("utf-8"),
            capture_output=True,
            timeout=(timeout_ms / 1000.0) if timeout_ms else None,
            check=False,
        )
        status = "ok" if completed.returncode == 0 else "error"
        duration_ms = int((time.monotonic() - start) * 1000)
        return CommandResult(
            status=status,
            stdout=completed.stdout.decode("utf-8", errors="replace"),
            stderr=completed.stderr.decode("utf-8", errors="replace"),
            exit_code=completed.returncode,
            duration_ms=duration_ms,
        )
    except subprocess.TimeoutExpired as exc:
        duration_ms = int((time.monotonic() - start) * 1000)
        return CommandResult(
            status="timeout",
            stdout=exc.stdout.decode("utf-8", errors="replace") if exc.stdout else "",
            stderr=exc.stderr.decode("utf-8", errors="replace") if exc.stderr else "",
            exit_code=-1,
            duration_ms=duration_ms,
        )
    except FileNotFoundError as exc:
        duration_ms = int((time.monotonic() - start) * 1000)
        return CommandResult(
            status="error",
            stdout="",
            stderr=str(exc),
            exit_code=-1,
            duration_ms=duration_ms,
        )


def build_stdin_payload(arguments: Dict, session: Optional[Dict]) -> str:
    payload = {"arguments": arguments or {}, "session": session or {}}
    return json.dumps(payload)
