.PHONY: all bridge run build check clean

BRIDGE_BIN := bridge/ohg-bridge

all: build

bridge:
	cd bridge && go build -o ohg-bridge .

run: bridge
	cargo run

build: bridge
	cargo build --release
	@mkdir -p dist
	@cp target/release/openhongguo-gpui dist/
	@cp $(BRIDGE_BIN) dist/
	@echo "构建完成: dist/openhongguo-gpui + dist/ohg-bridge"

check:
	cd bridge && go vet ./... && go build -o /dev/null .
	cargo check

clean:
	rm -f $(BRIDGE_BIN)
	rm -rf dist
	cargo clean
