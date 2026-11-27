.PHONY: all help build all-static test check run package clean phony
# 版本和编译配置（与 Go 版一致：可由环境变量覆盖）
VERSION ?= $(shell git describe --tags --always 2>/dev/null || echo dev)
BUILD_DATE ?= $(shell date +%Y-%m-%d)

# 输出目录/文件名可用 BIN_DIR、BIN_NAME 覆盖
BIN_DIR ?= bin
BIN_NAME ?= ipck
HOST_TRIPLE := $(shell rustc -vV | sed -n 's/^host: //p')
TARGET ?= $(HOST_TRIPLE)

# 静态链接（Linux，musl）
STATIC_TARGETS := x86_64-unknown-linux-musl aarch64-unknown-linux-musl

# 交叉编译目标（需 rustup target add 及对应 linker）。
# macOS 目标需在 macOS 上构建（或使用 cargo-zigbuild）。
CROSS_TARGETS := \
	x86_64-unknown-linux-musl \
	aarch64-unknown-linux-musl \
	x86_64-pc-windows-gnu

CARGO := cargo
# 无网络环境可加 OFFLINE=1
ifdef OFFLINE
CARGO += --offline
endif

# 默认目标（显示帮助）
help:
	@echo "📜 构建命令选项:"
	@echo "  make build       # Release 编译当前平台 → $(BIN_DIR)/"
	@echo "  make all         # 编译所有交叉目标 (需已安装相应 target/linker)"
	@echo "  make package     # 编译 + 打包到 dist/ (含 sha256sums.txt)"
	@echo "  make test        # 运行单元测试"
	@echo "  make check       # fmt 检查 + clippy + test (需 rustup component)"
	@echo "  make clean       # 清理构建文件"
	@echo ""
	@echo "🔧 版本信息:"
	@echo "  VERSION=$(VERSION)  BUILD_DATE=$(BUILD_DATE)  TARGET=$(TARGET)"
	@echo ""
	@echo "🛠️ 用法示例:"
	@echo "  make build"
	@echo "  make build TARGET=x86_64-unknown-linux-gnu VERSION=v1.0.0"
	@echo "  make all-static  # 仅 Linux 静态版本 (musl，需 rustup target add x86_64-unknown-linux-musl)"

all: $(CROSS_TARGETS)

# ----------- 静态编译 -----------
# Linux 静态版本使用 musl 目标，需先 `rustup target add x86_64-unknown-linux-musl`；
# aarch64 还需要 aarch64-linux-gnu-gcc（见 release.yml）。
all-static: $(addprefix target-bin-,$(STATIC_TARGETS))

# 目标名 → 实际产物（all / all-static 共用）
x86_64-unknown-linux-musl: target-bin-x86_64-unknown-linux-musl
aarch64-unknown-linux-musl: target-bin-aarch64-unknown-linux-musl
x86_64-unknown-linux-gnu: phony
x86_64-pc-windows-gnu: target-bin-x86_64-pc-windows-gnu

.PHONY: phony
phony:

# 构建单个交叉目标：make target-bin-<triple>
target-bin-%:
	@echo "🛠️ 构建 $* ..."
	@mkdir -p "$(BIN_DIR)"
	IPCK_VERSION="$(VERSION)" IPCK_UPDATE_TIME="$(BUILD_DATE)" \
	  $(CARGO) build --release --target "$*"
	@ext=""; case "$*" in *windows*) ext=".exe";; esac; \
	  cp "target/$*/release/$(BIN_NAME)$$ext" "$(BIN_DIR)/$(BIN_NAME)-$*$$ext"; \
	  echo "  -> $(BIN_DIR)/$(BIN_NAME)-$*$$ext"
	@case "$*" in *musl*|*gnu*) \
	  file "$(BIN_DIR)/$(BIN_NAME)-$*$$ext" | grep -q "statically linked" \
	    && echo "✅ 静态链接" || echo "ℹ️ 动态链接 (glibc target)";; \
	esac

# ----------- 本地开发 ------------
build: phony
	$(MAKE) target-bin-$(TARGET)

test:
	$(CARGO) test

check:
	cargo fmt --check
	$(CARGO) clippy --all-targets -- -D warnings
	$(CARGO) test

# 直接运行本地 debug 版本，参数透传：make run ARGS="-v"
run:
	cargo run -- $(ARGS)

# ----------- 打包 -----------
package: all
	@echo "📦 智能打包发布文件..."
	@mkdir -p dist
	@for f in $(BIN_DIR)/*; do \
		name=$$(basename "$$f"); \
		case "$$name" in \
			*.exe) zip -j -q "dist/$$name.zip" "$$f" && echo "✅ 打包: $$name.zip" ;; \
			*) mkdir -p "dist/$$name" && cp "$$f" "dist/$$name/" \
			   && tar -czf "dist/$$name.tar.gz" -C dist "$$name" && rm -rf "dist/$$name" \
			   && echo "✅ 打包: $$name.tar.gz" ;; \
		esac; \
	done
	@cd dist && sha256sum * > sha256sums.txt && ls -lh
	@echo "🚀 打包完成 → dist/"

# ----------- 清理 ------------
clean:
	@echo "🧹 清理构建文件..."
	rm -rf target "$(BIN_DIR)" dist
	@echo "✅ 清理完成"
