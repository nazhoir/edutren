# Nyalakan Podman machine + container Edutren setelah Windows menyala ulang.
# Container berhenti rapi saat WSL shutdown, jadi restart policy saja tidak cukup.
podman machine start 2>&1 | Out-Null
podman start edutren-selfhosted-db-1 edutren-selfhosted-api-1 edutren-selfhosted-web-1 2>&1 | Out-Null
