# KIONOV.plan

Design a building in plan, section and 3D from a single model. KIONOV.plan is a desktop CAD and BIM application written in Rust. Start with the sample house, change a façade panel and check how the windows line up in both the drawing and the 3D view.

[Windows preview](https://kionov.com/en/plan/) · [Releases](https://github.com/KION-OV/KIONOV.plan/releases) · [Roadmap](../Plan-Rust/Roadmap.md) · [German documentation](../README.md)

**Source version 0.10.0** brings [hand-drawn floor plans](../Plan-Rust/Test/ENT-03/Skizzen.md), [building physics](../Plan-Rust/Test/Bauphysik/Arbeitsplatz.md) and [clash review](../Plan-Rust/Test/KOD-05/Kollisionen.md) into one workspace. You can trace a room, check its thermal boundary and locate a clash on the same model.

![A rendered view of the sample house showing the façade panels and window openings](../Plan-Rust/Test/REN-04/0.9.9-Feld-Cycles-01/Renderbild-002/Ansicht.png)

## Explore the sample house

| Try this | What to look for |
| --- | --- |
| [Compare façade materials](../Plan-Rust/Test/REN-04/Pruefbericht.md) | Keep the camera fixed and check whether the openings stay in place as you change the finish. |
| [Inspect a foundation](../Plan-Rust/Test/BIM-09/Gruendung.md) | Compare the levels shown in section with the quantities in the export. |
| [Place a house on a slope](../Plan-Rust/Test/LAND-01/Hanghaus.md) | Raise the house by 30 cm and compare the cut and fill volumes. |
| [Review the structural model](../Plan-Rust/Test/STR-12/Arbeitsbereich.md) | Follow the same element from the floor plan into the structural workspace and back. |

The structural workspace is under review in the current source tree. The [validation matrix](../Plan-Rust/Freigabematrix.md) records the scope of the checks. The examples use synthetic data. Validation for real projects and individual national requirements is still open.

## Build and run

Install Git, [stable Rust with Cargo](https://rustup.rs/) and a native C toolchain. The desktop app needs a graphical session. Clone the full repository so the component library is available alongside the Rust workspace.

```sh
git clone https://github.com/KION-OV/KIONOV.plan.git
cd KIONOV.plan/Plan-Rust
cargo run --locked --release -- --wohnhaus
```

The first build downloads the dependencies pinned in the lockfile. You can edit the sample house without an AI account. For Cycles rendering, configure Blender separately.

| From `Plan-Rust/` | Command |
| --- | --- |
| Open the hillside example | `cargo run --locked --release -- --hanghaus` |
| Open the design workspace | `cargo run --locked --release -- --entwurf` |
| Start the render studio | `cargo run --locked --release -- --rendern` |
| Run the workspace tests | `cargo test --workspace --locked --release` |

## Find your way around

- [Application and geometry code](../Plan-Rust/) · [Component library](../Bibliothek/) · [Shared 3D renderer](https://github.com/KION-OV/ansicht3d)
- [User guide](../Plan-Rust/Liesmich.md) · [Design guidelines](../KIONOV-Design/Standard.md) · [Structural model revisions](../Plan-Rust/Test/STR-13/Tragwerksstand.md)

The detailed guides and engineering notes are in German. To [report an issue](https://github.com/KION-OV/KIONOV.plan/issues), include the version, a small reproducible example and what you expected to see. Use synthetic data and keep client projects private. See the [contribution guide](../CONTRIBUTING.md) before opening a pull request.

## License

The application uses [AGPL-3.0-only](../LICENSE). The component library uses [Apache-2.0](../Bibliothek/LICENSE). See [licensing information](../LIZENZEN.md) for third-party components, fonts, icons and the KIONOV name and logo.
