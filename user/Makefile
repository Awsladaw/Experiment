.RECIPEPREFIX := >
.DEFAULT_GOAL := build

TARGET := riscv64gc-unknown-none-elf
TARGET_DIR := target/$(TARGET)/release
APPS := $(wildcard src/bin/*.rs)
ELFS := $(patsubst src/bin/%.rs,$(TARGET_DIR)/%,$(APPS))

.PHONY: build elf

elf: $(APPS)
>cargo build --release --bins

build: elf
>ls -lh $(ELFS)
