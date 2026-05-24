default:
    @just --list

# Run pre-commit hooks on all files, including autoformatting
pre-commit-all:
    pre-commit run --all-files

# Run 'cargo run' on the project
run *ARGS:
    cargo run {{ARGS}}

# Run 'cargo run --release' on the project
um:
    cargo run --release ./local/cmu.um

# Run 'bacon' to test and make docs (auto-recompiles)
watch *ARGS:
    bacon --job test-doc
