default: aoe2-groups-backend.hash

# Run the image locally with the local config files and a service-account key
# bind-mounted. Useful for verifying that the Sheets API call works against
# real tournament sheets.
test: aoe2-groups-backend.hash
	docker run \
		-v ${PWD}/tournaments.toml:/etc/aoe2-groups/config/tournaments.toml:ro \
		-v ${PWD}/sheet-ids.toml:/etc/aoe2-groups/secrets/sheet-ids.toml:ro \
		-v ${PWD}/service-account.json:/etc/aoe2-groups/secrets/service-account.json:ro \
		-e TOURNAMENTS_PATH=/etc/aoe2-groups/config/tournaments.toml \
		-e SHEET_IDS_PATH=/etc/aoe2-groups/secrets/sheet-ids.toml \
		-e GOOGLE_APPLICATION_CREDENTIALS=/etc/aoe2-groups/secrets/service-account.json \
		-p 8080:8080 \
		--rm -it aoe2-groups-backend:latest

aoe2-groups-backend.hash: Dockerfile Cargo.toml Cargo.lock $(shell find src -type f)
	docker buildx build --iidfile $@ --tag aoe2-groups-backend .

.PHONY: default test
