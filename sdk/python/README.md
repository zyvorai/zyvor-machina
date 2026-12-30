# Machina Python SDK

Standard-library-only client for the Machina controller API.

```python
from machina import Client
c = Client("https://10.0.0.5:5093", token="<API key>")
t = c.create_vm("web-1", vcpus=4, memory="8Gi",
                template="ubuntu-24.04@1.0.0",  # see c.list_templates(); without one the disk is blank
                ssh_public_key="ssh-ed25519 AAAA...")
c.wait_task(t.task_id)
print(c.find_vm_by_name("web-1"))
```

With a `template`, a disk file left by a deleted machine of the same name is **deleted** and rebuilt from the image.

Run the tests with `python -m unittest discover -s tests`.
