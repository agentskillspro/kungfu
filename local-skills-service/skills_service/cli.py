from __future__ import annotations

import argparse
import logging

from .server import run_server


def main() -> None:
    parser = argparse.ArgumentParser(description="Run the local skills service")
    parser.add_argument("--skills-dir", default="skills", help="Path to skill packages (default: skills)")
    parser.add_argument("--host", default="127.0.0.1", help="Bind host (default: 127.0.0.1)")
    parser.add_argument("--port", type=int, default=8400, help="Bind port (default: 8400)")
    parser.add_argument("--log-level", default="INFO", help="Logging level (default: INFO)")
    args = parser.parse_args()

    logging.basicConfig(level=getattr(logging, args.log_level.upper(), logging.INFO), format="%(asctime)s [%(levelname)s] %(message)s")
    run_server(args.skills_dir, args.host, args.port)


if __name__ == "__main__":  # pragma: no cover
    main()
