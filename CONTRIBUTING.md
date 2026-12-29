# Contributing

Reports that can be reproduced, tests on other cards and builds, and code are welcome.

- Look through the [known issues](docs/KNOWN_ISSUES.md) and the open [issues](https://github.com/noasden/VIPT/issues) first.
- For a report, [what helps](docs/TROUBLESHOOTING.md#reporting-a-problem) is short: versions, card, settings, place, a picture with F4 on and one with F4 off, the log.
- For a change to the light, show the same view before, after, and with path tracing off. Look at it in motion too.
- For a change to the speed, measure the same place with the same settings, without frame generation, more than once and in turns.
- One problem per pull request, small and easy to take back. Run `cargo test --release` in `vipt`, and `vipt\tools\shaders.ps1` after a change to a shader. Say on which builds you tried it and on which you did not.
- What a single build needs stays in the files that deal with builds (`names.rs`, `maps.rs`, `numbers.rs`), not in the light.
- Never add files of the game, saves, programs of a build, or libraries of NVIDIA or Microsoft.

The project is under GPL-3.0, and so is what you add to it. Name the authors of what you bring in, and say which AI tools you used, if any.
