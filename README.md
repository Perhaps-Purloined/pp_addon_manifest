# pp_addon_manifest

The `manifest.json` format for [Perhaps Purloined](https://github.com/Perhaps-Purloined/perhaps_purloined) add-ons, with a function to validate it.

The game uses this crate to read add-ons, and you can use it for your own tools too, for example to check an add-on before publishing it. Changes to the format are tagged, so it's easy to see how it evolved.

## The manifest

Every add-on has a `manifest.json` at the root of its repository:

```json
{
    "addon": "farm_tools_x_alchemy",
    "display_name": "Farm Tools x Alchemy",
    "description": "Lets farm tools be used in alchemy recipes.",
    "format_version": "0.0.2",
    "version": "0.1.0",
    "dependencies": {
        "farm_tools": "1.2",
        "alchemy": { "version": "0.3", "git": "https://github.com/owner/alchemy" }
    }
}
```

| Field | Required | Description |
| --- | --- | --- |
| `addon` | yes | Unique id. Lowercase letters, digits and underscores, starting with a letter, up to 64 characters. |
| `display_name` | yes | Name shown to players. |
| `description` | no | Short description shown to players. |
| `format_version` | yes | Version of this manifest format. Currently `0.0.2`. |
| `version` | yes | Version of the add-on, as `MAJOR.MINOR.PATCH`. Pre-release and build parts like `-beta` aren't supported. |
| `dependencies` | no | Other add-ons this one needs, by id. |

A dependency is either a version requirement, like `"1.2"`, or a table with a `version` and an optional `git` URL. Version requirements follow [Cargo's rules](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#version-requirement-syntax), so `"1.2"` means `>=1.2.0, <2.0.0`. For now, git URLs have to point to a GitHub repository.

The core add-on is a dependency like any other, it's just embedded in the game.

Unknown fields are rejected, so a typo like `dependecies` gets caught instead of ignored.

## Usage

```toml
[dependencies]
pp_addon_manifest = { git = "https://github.com/Perhaps-Purloined/pp_addon_manifest", tag = "v0.2.0" }
```

```rust
use pp_addon_manifest::AddonManifest;

let bytes = std::fs::read("manifest.json")?;
match AddonManifest::from_json(&bytes) {
    Ok(manifest) => println!("{} {}", manifest.display_name, manifest.version),
    Err(error) => eprintln!("{error}"),
}
```

`validate` returns every problem it finds, not just the first one.

## License

Licensed under either of

* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
* MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
