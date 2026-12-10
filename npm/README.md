# npm packages

| Package | Contents |
| --- | --- |
| `cincel` | A small launcher (`bin/cincel.js`) that runs the native binary for the machine. `npx cincel mcp` serves MCP. |
| `@cincel-3d/<platform>` | One native `cincel` binary each, listed in [cincel/platforms.json](cincel/platforms.json). npm installs only the one matching `os`, `cpu` and, on Linux, `libc`. |
| `@cincel-3d/engine` | The engine in WebAssembly for browsers and Node ([engine/README.md](engine/README.md)). |

The release workflow ([../.github/workflows/release.yml](../.github/workflows/release.yml)) builds
and publishes all of them from a `vX.Y.Z` tag. To build them by hand:

## Native packages

1. Build `cincel` for each target with `cargo build --profile dist --target <rust target> -p cincel-cli`
   and copy each binary to `<folder>/<rust target>/cincel[.exe]`.
2. `node npm/build_platforms.ts <folder> <version>` writes every package to `npm/dist/`.

## @cincel-3d/engine

Needs the `wasm32-unknown-unknown` Rust target and the wasm-bindgen CLI at the exact version
`crates/cincel-wasm/Cargo.toml` pins:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version <pinned version>
cd npm/engine
npm run build    # cargo build --profile dist + wasm-bindgen into wasm/
npm test         # set CINCEL_CLI to a native cincel to also compare export bytes
```

## Publishing

A `vX.Y.Z` tag publishes every package through npm trusted publishing: the workflow proves its
identity to npm with GitHub's OIDC token, so no npm token is stored, and every version carries
provenance. It then lists the server in the MCP registry, also through OIDC: [../server.json](../server.json),
whose `name` must equal `mcpName` in [cincel/package.json](cincel/package.json).

### The first version

npm lets a trusted publisher be set up only for a package that already exists, so the first version
is published by hand, from a maintainer's session (npm 11.15 or newer, two-factor authentication on):

1. Run the release workflow by hand (Actions → release → Run workflow). It builds and packs without
   publishing.
2. Download its `npm-packages` artifact (`gh run download <run id> -n npm-packages -D packages`).
3. `npm login`, then publish the platform packages first, the launcher, then the engine:
   `npm publish packages/<file>.tgz --access public` for each.
4. Trust the workflow for each package:
   `npm trust github <package> --repo cincel-3d/cincel --file release.yml --env npm --allow-publish`.
5. Tag `v<version>` and push it. The workflow skips the versions already on npm, lists the server
   in the MCP registry and makes the GitHub release.
