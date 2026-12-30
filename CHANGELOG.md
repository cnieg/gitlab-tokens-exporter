# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]
## [4.0.0] - 2026-12-30

### 🐛 Bug Fixes

- *(typo)* Hardcoded type ([58a564e](https://github.com/cnieg/gitlab-tokens-exporter/commit/58a564efae2ecf32906be49ea4f8e9250e64126b))
- *(deps)* Update rust crate parse_link_header to 0.5.1 ([7f9843c](https://github.com/cnieg/gitlab-tokens-exporter/commit/7f9843cf25be274956f1a81b5ac22eb2e06174dc))

### 💼 Other

- Configure `global-min-publish-age` ([61bb614](https://github.com/cnieg/gitlab-tokens-exporter/commit/61bb61483fbec51ca55846b29bbdfab7a5e36671))

### 🚜 Refactor

- Use a semaphore to better control concurrent requests ([6e6f904](https://github.com/cnieg/gitlab-tokens-exporter/commit/6e6f904a5e99f59a4b813e225ac6f681005531ac))
- [**breaking**] GitLab tokens handling and Prometheus metrics generation ([acd465b](https://github.com/cnieg/gitlab-tokens-exporter/commit/acd465bb6eec9c212571b81dfe455c52d7801bae))

### 🎨 Styling

- *(clippy)* Allow `rest_pattern_accessible_field` lint ([e05715b](https://github.com/cnieg/gitlab-tokens-exporter/commit/e05715b45bba53f3f165326f6fe94c05aad0795d))
- *(clippy)* Remove unfulfilled lint ([9be60ba](https://github.com/cnieg/gitlab-tokens-exporter/commit/9be60ba943be46392753375ec7412026e990d9ba))
- Rename structs ([4faf742](https://github.com/cnieg/gitlab-tokens-exporter/commit/4faf7428de2490893f9701420ce2455742e1b229))
- *(git-cliff)* Include commit IDs in the changelog ([0345a66](https://github.com/cnieg/gitlab-tokens-exporter/commit/0345a662e7910ac062d949842d27bd19fd8fe415))

### ⚙️ Miscellaneous Tasks

- *(deps)* Update alpine docker tag to v3.24.2 ([b280d87](https://github.com/cnieg/gitlab-tokens-exporter/commit/b280d871c8ca0c747f6f45a6fa14fe8ec8f9e8c3))
- *(deps)* Update docker/setup-buildx-action action to v4.4.1 ([f89912a](https://github.com/cnieg/gitlab-tokens-exporter/commit/f89912a67c53bd6293ea49b34d0983263604dc4c))
- *(deps)* Update docker/build-push-action action to v7.4.0 ([81afe92](https://github.com/cnieg/gitlab-tokens-exporter/commit/81afe920bde4f4487f01d2d4f349cf4d16de7bfe))
- *(deps)* Update release-plz/action action to v0.5.139 ([9322ae7](https://github.com/cnieg/gitlab-tokens-exporter/commit/9322ae790965b22b3eb811868ac9ff3eb801c471))
- *(deps)* Update rust docker tag to v1.99.0 ([5b9cb9d](https://github.com/cnieg/gitlab-tokens-exporter/commit/5b9cb9ddf2f794ccc09adfa50cb4e7aead4c97bf))
- *(deps)* Update rust crate tokio to v1.54.1 ([f712cc8](https://github.com/cnieg/gitlab-tokens-exporter/commit/f712cc8ae45742881c8ed32a4ea0bcbc8ae1d51f))
- *(deps)* Update rust crate serde_json to v1.0.154 ([5c637a7](https://github.com/cnieg/gitlab-tokens-exporter/commit/5c637a75ac641c2e9532e4452ed146f8bf6e7c1c))
- *(deps)* Update alpine docker tag to v3.24.3 ([534624b](https://github.com/cnieg/gitlab-tokens-exporter/commit/534624b13284a58ee820c9727ec26c8e8622c250))
- *(deps)* Update release-plz/action action to v0.5.148 ([812d526](https://github.com/cnieg/gitlab-tokens-exporter/commit/812d526b172d1afeb75f88b7432231a2b4958714))
- *(deps)* Update docker/login-action action to v4.7.0 ([2f78a0b](https://github.com/cnieg/gitlab-tokens-exporter/commit/2f78a0bc67973a95a05f43b8d6aa82bd0035e3c3))
- *(deps)* Update rust docker tag to v1.99.1 ([2b8dc86](https://github.com/cnieg/gitlab-tokens-exporter/commit/2b8dc86e8c59de9c60ef465f7029dc3ae2cc88ef))
- *(deps)* Update rust docker tag to v1.100.0 ([c86905f](https://github.com/cnieg/gitlab-tokens-exporter/commit/c86905fa8bc7f3d4e9764f6d5f6177b921abaf7e))
- Split `token.rs` into multiple files ([562eadd](https://github.com/cnieg/gitlab-tokens-exporter/commit/562eadd0bb1ed3e630ee6e845e7905c3a49f4f4d))
- Add security audit ([8ef03a1](https://github.com/cnieg/gitlab-tokens-exporter/commit/8ef03a1e763263f7716395d5d8cce9bad1bc52eb))
- *(release-plz)* Disable auto dependencies update ([f5291b9](https://github.com/cnieg/gitlab-tokens-exporter/commit/f5291b9476e5b6d17e5a24e005bb8fb4ea8c9972))
- Use explicit dependency versions ([b6fa7f9](https://github.com/cnieg/gitlab-tokens-exporter/commit/b6fa7f94adfd66dc657d0b8408410f9b65401227))
- Update indirect dependencies ([e1194ba](https://github.com/cnieg/gitlab-tokens-exporter/commit/e1194bad58cbfe4ca134f8230ba7ce3475879209))
- *(deps)* Update docker/login-action action to v4.8.0 ([5a0adeb](https://github.com/cnieg/gitlab-tokens-exporter/commit/5a0adeb9de9d6d158d96677fc06d11a435321aac))
- *(deps)* Update release-plz/action action to v0.5.149 ([893c59c](https://github.com/cnieg/gitlab-tokens-exporter/commit/893c59c4ec437cf730403684f79e9c7fe639ff73))
- *(deps)* Update alpine docker tag to v3.25.0 ([c1d70e5](https://github.com/cnieg/gitlab-tokens-exporter/commit/c1d70e5604304b6f3c1cdebc2fd3397028eec4c5))
- *(deps)* Update rust docker tag to v1.100.1 ([fdadbdd](https://github.com/cnieg/gitlab-tokens-exporter/commit/fdadbddf6d11adfc177e1a289b9e8757ad361923))
- *(deps)* Update alpine docker tag to v3.25.1 ([1a330cf](https://github.com/cnieg/gitlab-tokens-exporter/commit/1a330cfbfe0ef863812a43c0bfb613ebfee1d014))
- *(deps)* Update release-plz/action action to v0.5.150 ([e9bded2](https://github.com/cnieg/gitlab-tokens-exporter/commit/e9bded25e441e283bacbc75cf62715c36855ef58))
- *(deps)* Update peter-evans/dockerhub-description action to v5.0.1 ([84086d8](https://github.com/cnieg/gitlab-tokens-exporter/commit/84086d8c0b10dfa711c445d09780105ea063471e))
## [3.3.2] - 2026-09-14

### 🐛 Bug Fixes

- Escape prometheus label values ([#222](https://github.com/cnieg/gitlab-tokens-exporter/pull/222))

### 🎨 Styling

- *(clippy)* Fix unused_async_trait_impl lint

### 🧪 Testing

- `min_access_level` parameter value

### ⚙️ Miscellaneous Tasks

- *(deps)* Update rust docker tag to v1.98.0
- *(deps)* Update release-plz/action action to v0.5.132
- *(deps)* Update release-plz/action action to v0.5.133
- *(deps)* Update rust crate reqwest to v0.13.5
- *(deps)* Update release-plz/action action to v0.5.134
- *(deps)* Update release-plz/action action to v0.5.135
- *(deps)* Update rust docker tag to v1.98.1
- *(deps)* Update release-plz/action action to v0.5.137
- Update github runner image
## [3.3.1] - 2026-08-19

### 🐛 Bug Fixes

- `min_access_level` parameter value

### ⚙️ Miscellaneous Tasks

- *(deps)* Update docker/login-action action to v4.6.0
- *(deps)* Update docker/setup-buildx-action action to v4.3.0
## [3.3.0] - 2026-07-27

### 🚀 Features

- Filter user tokens by username
- *(env)* Override any existing environment variables of the same name

### 💼 Other

- *(github)* Use sha1 instead of tags for github actions
- *(Dockerfile)* Use digests

### ⚡ Performance

- Remove clone call
- Move regex definition in CONFIG (to instantiate once)

### 🎨 Styling

- *(clippy)* Fix inline_trait_bounds lint

### ⚙️ Miscellaneous Tasks

- *(deps)* Update rust docker tag to v1.97.0
- *(deps)* Update rust crate tokio to v1.52.4
- *(deps)* Update rust crate regex to v1.13.1
- *(deps)* Update rust crate serde_repr to v0.1.21
- *(deps)* Update rust crate serde to v1.0.229
- *(deps)* Update rust crate anyhow to v1.0.104
- *(deps)* Update rust crate tokio to v1.53.0
- *(deps)* Update rust crate tokio to v1.53.1
- *(deps)* Update rust crate serde_json to v1.0.151
- Rename variable
- *(deps)* Update rust docker tag to v1.97.1
- *(deps)* Update docker/login-action action to v4.5.1
## [3.2.0] - 2026-07-04

### 🚀 Features

- Retry transient gitlab API errors with exponential backoff

### ⚙️ Miscellaneous Tasks

- *(deps)* Update rust crate anyhow to v1.0.103
- *(deps)* Update actions/checkout action to v7
## [3.1.0] - 2026-06-17

### 🚀 Features

- Use anyhow to add context to all errors

### 🚜 Refactor

- Use a `Config` struct
- Configuration globally available via the static variable `CONFIG`
- *(deserialize_optional_date)* Easier to read
- *(state_actor)* Reduce code duplication using new traits
- *(config)* New `get_bool_or_false()` function

### 📚 Documentation

- Fix metric name and labels

### ⚡ Performance

- Remove a call to `clone()`

### 🎨 Styling

- Log output == actual output

### ⚙️ Miscellaneous Tasks

- Fix comments
- *(deps)* Update rust docker tag to v1.94.1
- *(deps)* Update rust crate tokio to v1.51.0
- *(config)* Migrate config renovate.json
- *(deps)* Update rust crate tokio to v1.51.1
- Remove call to deprecated function `danger_accept_invalid_certs()`
- *(deps)* Update rust crate parse_link_header to v0.4.1
- *(deps)* Update rust crate axum to v0.8.9
- *(deps)* Update rust crate tokio to v1.52.1
- *(deps)* Update alpine docker tag to v3.23.4
- *(deps)* Update rust docker tag to v1.95.0
- *(deps)* Update rust crate reqwest to v0.13.3
- *(deps)* Update rust crate tokio to v1.52.2
- *(deps)* Update rust crate tokio to v1.52.3
- *(deps)* Update rust crate serde_json to v1.0.150
- *(deps)* Update rust crate reqwest to v0.13.4
- *(deps)* Update rust crate chrono to v0.4.45
- *(deps)* Update rust crate regex to v1.12.4
- *(deps)* Update alpine docker tag to v3.24.0
- *(deps)* Update rust docker tag to v1.96.0
- *(deps)* Update alpine docker tag to v3.24.1
- *(Dockerfile)* Use `&&` instead of `;` when chaining multiple commands
- *(musl-cross)* Check sha256sum value
- *(musl-cross)* Update to 20260515
- Remove unnecessary dev dependency
- Remove useless conversion
## [3.0.2] - 2026-03-18

### 🎨 Styling

- Replace tab with spaces

### ⚙️ Miscellaneous Tasks

- *(deps)* Update docker/login-action action to v4
- *(deps)* Update rust crate tracing-subscriber to v0.3.23
- *(deps)* Update rust crate once_cell to v1.21.4
- *(deps)* Update docker/setup-buildx-action action to v4
- *(deps)* Update docker/build-push-action action to v7
- *(deps)* Update rust docker tag to v1.94.0
- Optimize for size
## [3.0.1] - 2026-03-03

### 🐛 Bug Fixes

- *(Dockerfile)* Fix directories access rights

### ⚙️ Miscellaneous Tasks

- *(deps)* Update rust crate tokio to v1.50.0
## [3.0.0] - 2026-02-27

### 🚀 Features

- *(metrics)* [**breaking**] Unify token metrics name

### ⚙️ Miscellaneous Tasks

- More idiomatic syntax
- Use axum .with_graceful_shutdown()
- Refactor `use` declarations
- Smaller OCI image
- *(Dockerfile)* Use POSIX sh syntax
- *(deps)* Update rust crate chrono to v0.4.44
- Disallow the `ref_patterns` lint
## [2.5.7] - 2026-02-13

### 🎨 Styling

- *(clippy)* Allow `doc_paragraphs_missing_punctuation` lint

### ⚙️ Miscellaneous Tasks

- Simplify PR pipeline
- Use release-plz
- *(deps)* Update rust crate reqwest to v0.13.2
- *(deps)* Update rust docker tag to v1.93.1
- *(deps)* Update rust crate regex to v1.12.3
