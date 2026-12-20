PKG_ID := $(shell yq e ".id" manifest.yaml)
PKG_VERSION := $(shell yq e ".version" manifest.yaml)
TS_FILES := $(shell find ./scripts -name '*.ts')

.PHONY: all verify clean

all: verify

verify: $(PKG_ID).s9pk
	start-sdk verify s9pk $(PKG_ID).s9pk

clean:
	rm -f $(PKG_ID).s9pk image.tar docker-images/x86_64.tar docker-images/aarch64.tar scripts/embassy.js LICENSE icon.png

LICENSE: ../../LICENSE
	cp ../../LICENSE LICENSE

icon.png: ../../web/public/logo.png
	cp ../../web/public/logo.png icon.png

scripts/embassy.js: $(TS_FILES)
	deno bundle scripts/embassy.ts scripts/embassy.js

# StartOS 0.3.5 packs one docker archive per architecture. `type=docker` cannot
# export a multi-platform manifest list.
docker-images/x86_64.tar: Dockerfile docker_entrypoint.sh
	mkdir -p docker-images
	docker buildx build \
		--build-arg BLVM_UI_TAG=$(PKG_VERSION) \
		--platform linux/amd64 \
		--output type=docker,dest=docker-images/x86_64.tar \
		.

docker-images/aarch64.tar: Dockerfile docker_entrypoint.sh
	mkdir -p docker-images
	docker buildx build \
		--build-arg BLVM_UI_TAG=$(PKG_VERSION) \
		--platform linux/arm64 \
		--output type=docker,dest=docker-images/aarch64.tar \
		.

$(PKG_ID).s9pk: manifest.yaml instructions.md LICENSE icon.png docker-images/x86_64.tar docker-images/aarch64.tar scripts/embassy.js
	start-sdk pack
