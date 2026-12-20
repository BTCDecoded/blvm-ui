PKG_ID := $(shell yq e ".id" manifest.yaml)
PKG_VERSION := $(shell yq e ".version" manifest.yaml)
TS_FILES := $(shell find ./scripts -name '*.ts')

.PHONY: all verify clean

all: verify

verify: $(PKG_ID).s9pk
	start-sdk verify s9pk $(PKG_ID).s9pk

clean:
	rm -f $(PKG_ID).s9pk image.tar scripts/embassy.js LICENSE icon.png

LICENSE: ../../LICENSE
	cp ../../LICENSE LICENSE

icon.png: ../../web/public/logo.png
	cp ../../web/public/logo.png icon.png

scripts/embassy.js: $(TS_FILES)
	deno bundle scripts/embassy.ts scripts/embassy.js

image.tar: Dockerfile docker_entrypoint.sh
	DOCKER_CLI_EXPERIMENTAL=enabled docker buildx build \
		--build-arg BLVM_UI_TAG=$(PKG_VERSION) \
		--platform linux/amd64,linux/arm64 \
		--output type=docker,dest=image.tar \
		.

$(PKG_ID).s9pk: manifest.yaml instructions.md LICENSE icon.png image.tar scripts/embassy.js
	start-sdk pack
