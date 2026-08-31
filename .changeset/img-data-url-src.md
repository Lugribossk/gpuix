---
'@gpuix/native': minor
'@gpuix/react': minor
---

`<img src>` accepts `data:` URLs, so in-memory image bytes render without a
file on disk.

```tsx
<img
  src={'data:image/png;base64,' + Buffer.from(bytes).toString('base64')}
  objectFit="cover"
  style={{ width: 300, height: 170 }}
/>
```

Base64 and percent-encoded payloads decode once per prop change, and GPUI
caches the rasterized frames by content hash. Every format GPUI decodes works,
including animated GIFs and SVG. A malformed data URL shows the same fallback as a missing file.
