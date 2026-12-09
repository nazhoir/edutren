# Nyalakan Podman machine + container Postren setelah Windows menyala ulang.
# Container berhenti rapi saat WSL shutdown, jadi restart policy saja tidak cukup.
podman machine start 2>&1 | Out-Null
podman start postren-selfhosted-db-1 postren-selfhosted-api-1 postren-selfhosted-web-1 2>&1 | Out-Null
