# Machina TypeScript SDK (GA v1)

```bash
cd sdk/typescript && npm install && npm run build
```

```typescript
import { MachinaClient } from '@zyvor/machina-sdk'

const client = new MachinaClient({
  baseUrl: 'http://127.0.0.1:5093',
  username: 'admin',
  password: process.env.MACHINA_CONTROLLER_PASS!,
})

const health = await client.health()
const slos = await client.observabilityOverview()
```

Create a machine from an image (`listTemplates()` shows them):

```typescript
await client.createVm({ name: 'web-1', template: 'ubuntu-24.04@1.0.0', sshPublicKey: 'ssh-ed25519 AAAA...' })
```

With a `template`, a disk file left by a deleted machine of the same name is **deleted** and rebuilt from the image.
