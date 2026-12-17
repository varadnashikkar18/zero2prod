
#!/usr/bin/env bash
set -x
set -eo pipefail

# Check if sqlx-cli is installed
if ! [ -x "$(command -v sqlx)" ]; then
    echo >&2 "Error: sqlx is not installed."
    echo >&2 "Use:"
    echo >&2 "
cargo install --version='~0.8' sqlx-cli \
    --no-default-features --features rustls,postgres"
    exit 1
fi

# Database configuration
DB_PORT="${POSTGRES_PORT:=5432}"
SUPERUSER="${SUPERUSER:=postgres}"
SUPERUSER_PWD="${SUPERUSER_PWD:=password}"

APP_USER="${APP_USER:=app}"
APP_USER_PWD="${APP_USER_PWD:=secret}"
APP_DB_NAME="${APP_DB_NAME:=newsletter}"

CONTAINER_NAME="postgres"

# Docker setup (skip if SKIP_DOCKER is set)
if [[ -z "${SKIP_DOCKER}" ]]; then

    # Launch PostgreSQL using Docker
    docker run \
        --env POSTGRES_USER="${SUPERUSER}" \
        --env POSTGRES_PASSWORD="${SUPERUSER_PWD}" \
        --publish "${DB_PORT}":5432 \
        --detach \
        --name "${CONTAINER_NAME}" \
        --health-cmd="pg_isready -U ${SUPERUSER} || exit 1" \
        --health-interval=1s \
        --health-timeout=5s \
        --health-retries=5 \
        postgres -N 1000

    # Wait until PostgreSQL is healthy
    until [ \
        "$(docker inspect -f "{{.State.Health.Status}}" ${CONTAINER_NAME})" == \
        "healthy" \
    ]; do
        >&2 echo "Postgres is still unavailable - sleeping"
        sleep 1
    done

    >&2 echo "Postgres is up and running on port ${DB_PORT}!"

    # Create application user
    CREATE_QUERY="CREATE USER ${APP_USER} WITH PASSWORD '${APP_USER_PWD}';"

    docker exec -it "${CONTAINER_NAME}" \
        psql -U "${SUPERUSER}" -c "${CREATE_QUERY}"

    # Grant database creation permission
    GRANT_QUERY="ALTER USER ${APP_USER} CREATEDB;"

    docker exec -it "${CONTAINER_NAME}" \
        psql -U "${SUPERUSER}" -c "${GRANT_QUERY}"

fi

# Configure database connection
DATABASE_URL="postgres://${APP_USER}:${APP_USER_PWD}@localhost:${DB_PORT}/${APP_DB_NAME}"
export DATABASE_URL

# Create database
sqlx database create

# Run database migrations
sqlx migrate run
