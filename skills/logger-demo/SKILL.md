# Logger Demo

Demonstrates OpenSkills host functions including:
- Logging (log_info, log_warn, log_error, log_debug)
- Time (time_now)
- Environment variables (env_get)

## Usage

Send a message to log:

```json
{
  "message": "Hello from skill!",
  "log_level": "info"
}
```

The skill will log the message at the specified level and return the timestamp.

## Capabilities

This skill requires access to:
- `USER` environment variable
- `HOME` environment variable
