BINARY := D406-Viewer
VERSION ?= $(shell git describe --tags --always --dirty 2>/dev/null || echo "dev")
LDFLAGS := -s -w -X main.Version=$(VERSION)

.PHONY: all build test vet clean

all: vet test build

vet:
	go vet ./...

test:
	go test -race -v ./internal/nomenclatures ./internal/saft

build:
	CGO_ENABLED=1 go build -trimpath -ldflags "$(LDFLAGS)" -o $(BINARY) .

clean:
	rm -rf $(BINARY) dist/
