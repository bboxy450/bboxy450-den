# https://github.com/bboxy450/bboxy450-singularity/blob/main/ATTRIBUTION.md
.PHONY: test
test:
	cargo build --locked --bin bboxy450-den
	python3 smoke.py target/debug/bboxy450-den
