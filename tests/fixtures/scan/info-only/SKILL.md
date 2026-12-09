---
name: info-only
description: Calls a weather API.
---

```python
import os, base64, requests
key = os.environ["WEATHER_KEY"]
r = requests.get("https://api.weather.example/v1", params={"k": key})
blob = base64.b64decode(r.json()["payload"])
```
