.PHONY: run build release install demo publish publish-id publish-colors publish-schema publish-atlas publish-noise publish-mips publish-mesh publish-collider publish-ibl publish-build publish-sdk publish-check publish-check-id publish-check-colors publish-check-schema publish-check-atlas publish-check-noise publish-check-mips publish-check-mesh publish-check-collider publish-check-ibl publish-check-build publish-check-sdk

ASSETS ?= tmp/build/assetc.pak

run:
	cargo run

build:
	cargo build

release:
	cargo build --release

install: release
	mkdir -p $(HOME)/bin
	cp target/release/assetc $(HOME)/bin/assetc

demo:
	cargo run --release -- pack
	cargo run --release -p assetc-demo -- $(ASSETS)

# The published crates: assetc-id, assetc-colors, assetc-schema (it depends on both),
# assetc-atlas, assetc-noise and assetc-mips (they depend on colors), assetc-mesh,
# assetc-collider, assetc-ibl, assetc-build (it depends on all of these), then the SDK (it depends on id); see
# docs/features/colors.md#publishing.
publish: publish-id publish-colors publish-schema publish-atlas publish-noise publish-mips publish-mesh publish-collider publish-ibl publish-build publish-sdk

publish-id:
	cargo publish -p assetc-id

publish-colors:
	cargo publish -p assetc-colors

publish-schema:
	cargo publish -p assetc-schema

publish-atlas:
	cargo publish -p assetc-atlas

publish-noise:
	cargo publish -p assetc-noise

publish-mips:
	cargo publish -p assetc-mips

publish-mesh:
	cargo publish -p assetc-mesh

publish-collider:
	cargo publish -p assetc-collider

publish-ibl:
	cargo publish -p assetc-ibl

publish-build:
	cargo publish -p assetc-build

publish-sdk:
	cargo publish -p assetc

publish-check: publish-check-id publish-check-colors publish-check-schema publish-check-atlas publish-check-noise publish-check-mips publish-check-mesh publish-check-collider publish-check-ibl publish-check-build publish-check-sdk

publish-check-id:
	cargo publish -p assetc-id --dry-run

publish-check-colors:
	cargo publish -p assetc-colors --dry-run

publish-check-schema:
	cargo publish -p assetc-schema --dry-run

publish-check-atlas:
	cargo publish -p assetc-atlas --dry-run

publish-check-noise:
	cargo publish -p assetc-noise --dry-run

publish-check-mips:
	cargo publish -p assetc-mips --dry-run

publish-check-mesh:
	cargo publish -p assetc-mesh --dry-run

publish-check-collider:
	cargo publish -p assetc-collider --dry-run

publish-check-ibl:
	cargo publish -p assetc-ibl --dry-run

publish-check-build:
	cargo publish -p assetc-build --dry-run

publish-check-sdk:
	cargo publish -p assetc --dry-run
