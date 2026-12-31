# Contributing to Modus

To report a problem or suggest a feature, [open an issue](https://github.com/leon4z/Modus/issues/new/choose). Please discuss larger changes there before you start.

## License of contributions

Modus is released under [GPL-3.0](LICENSE). By submitting a contribution, you confirm that you have the right to submit it, and you agree that:

- your contribution is released under GPL-3.0; and
- Leon (leon4z), who maintains Modus, may also license it under other terms, including commercial and closed source licenses.

You keep the copyright to your contribution.

## Requirements

- Node.js 18 or newer
- Rust toolchain
- Tauri 2 CLI, used through the project scripts

## Run Modus

```bash
npm install
npm run tauri:dev
```

The development sandbox writes Modus app data to `~/.modus-dev/` and uses sandbox tool directories. To test against real local tool state before release, use the pre-release entry:

```bash
npm run tauri:pre-release
```

## Check your changes

```bash
npm test
npm run build
npm run verify
```

## Build

```bash
npm run tauri build
npm run tauri:build:pre-release -- --config '{"version":"1.0.1-test.1"}'
```
