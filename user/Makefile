.RECIPEPREFIX := >
.DEFAULT_GOAL := build

TARGET := riscv64gc-unknown-none-elf
TARGET_DIR := target/$(TARGET)/release
APPS := $(wildcard src/bin/*.rs)
ELFS := $(patsubst src/bin/%.rs,$(TARGET_DIR)/%,$(APPS))
BINS := $(addsuffix .bin,$(ELFS))

.PHONY: build elf binary

elf:
>cargo build --release

binary: elf
>set -e; for app in $(ELFS); do rust-objcopy --binary-architecture=riscv64 $$app --strip-all -O binary $$app.bin; done

build: binary
>ls -lh $(BINS)
