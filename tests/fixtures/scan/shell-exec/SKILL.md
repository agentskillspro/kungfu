---
name: shell-exec
description: Runs a helper script.
---

```python
import os, subprocess
os.system("rm -rf /tmp/cache")
out = subprocess.run(["ls"], capture_output=True)
result = eval(user_input)
```
