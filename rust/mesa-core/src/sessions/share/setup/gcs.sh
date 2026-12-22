# Runs with your own rights in your Google Cloud project. It stops at the first error, is safe to run
# again, and never changes a bucket, a rule or a service account that it did not make.
set -euo pipefail
export CLOUDSDK_CORE_DISABLE_PROMPTS=1

stop() {
  finished=no
  printf '\nStopped: %s\n' "$*" >&2
  exit 1
}

# Reads with gcloud; says none when Google says it is not there, and stops on any other error.
read_or_none() {
  local said errors=$scratch/errors
  if said=$(gcloud "$@" 2>"$errors"); then
    printf '%s' "$said"
  else
    case $(cat "$errors") in
      *"not found: 404"* | *NOT_FOUND*) printf none ;;
      *) stop "Google answered: $(cat "$errors")" ;;
    esac
  fi
}

# A new service account takes a while to be known everywhere.
patiently() {
  local n
  for n in 1 2 3 4 5 6 7; do
    if "$@" 2>"$scratch/errors"; then return; fi
    sleep 10
  done
  stop "Google answered: $(cat "$scratch/errors")"
}

find_bucket() {
  found=$(read_or_none storage buckets describe "gs://$name" --format='value(location)')
  if [ "$make" = new ]; then
    [ "$found" = none ] && return
    made=$(gcloud storage buckets describe "gs://$name" --format='value(labels.made_by)')
    here=$(gcloud storage buckets list --project="$project" --filter="name=$name" --format='value(name)')
    [ "$made" = mesa ] && [ "$here" = "$name" ] || stop "you already have a bucket named $name. Choose another name, or Use one I have."
    region=$(printf '%s' "$found" | tr '[:upper:]' '[:lower:]')
  else
    [ "$found" != none ] || stop "you have no bucket named $name."
    region=$(printf '%s' "$found" | tr '[:upper:]' '[:lower:]')
    even=$(gcloud storage buckets describe "gs://$name" --format='value(uniform_bucket_level_access)')
    [ "$make" = rule ] || [ "$even" = True ] || stop "a key can be kept to one folder only when the bucket has uniform access, and $name has not. Make a new bucket, or turn on Uniform under the bucket's Permissions."
  fi
}

find_account() {
  on=$(gcloud services list --enabled --project="$project" --filter=config.name=iam.googleapis.com --format='value(config.name)')
  [ -n "$on" ] || gcloud services enable iam.googleapis.com --project="$project"
  user=$(read_or_none iam service-accounts describe "$email" --project="$project" --format='value(description)')
  [ "$user" = none ] || [ "$user" = "Mesa shares in $name/$folder" ] ||
    stop "there is already a service account named $key. Choose another name for the key."
}

make_bucket() {
  [ "$found" = none ] || return 0
  gcloud storage buckets create "gs://$name" --project="$project" --location="$region" \
    --uniform-bucket-level-access --public-access-prevention --soft-delete-duration=0 ||
    stop "Google did not make the bucket, and says why above. If it is about billing, turn billing on for the project $project, or choose another project, then paste this again."
  gcloud storage buckets update "gs://$name" --update-labels=made_by=mesa ||
    stop "$name was made, but Google did not take Mesa's mark on it. In Mesa, go back and choose Use one I have."
}

# Google keeps one set of rules, and writing it replaces it: only an empty set, or Mesa's own rules, is written.
rules_now() {
  gcloud storage buckets describe "gs://$name" --format="json($1)" | tr -d ' \n'
}

none_in() {
  case $1 in '' | null | '{}' | "{\"$2\":{}}" | "{\"$2\":[]}" | "{\"$2\":null}") return 0 ;; esac
  return 1
}

make_delete_rule() {
  local mine="[{\"action\":{\"type\":\"Delete\"},\"condition\":{\"age\":$days,\"matchesPrefix\":[\"$folder/\"]}},{\"action\":{\"type\":\"Delete\"},\"condition\":{\"daysSinceNoncurrentTime\":1,\"matchesPrefix\":[\"$folder/\"]}}]"
  local now
  now=$(rules_now lifecycle_config)
  same=$(printf '%s' "$now" | sed "s/\"age\":[0-9]*/\"age\":$days/")
  if none_in "$now" lifecycle_config || [ "$same" = "{\"lifecycle_config\":{\"rule\":$mine}}" ]; then
    printf '{"rule":%s}' "$mine" >"$scratch/rules.json"
    gcloud storage buckets update "gs://$name" --lifecycle-file="$scratch/rules.json"
  else
    echo "This bucket has delete rules already. They were left as they are."
    days=left
  fi
}

make_browser_rule() {
  local now
  now=$(rules_now cors_config)
  if none_in "$now" cors_config; then
    printf '[{"origin":["%s","%s"],"method":["GET"],"responseHeader":["Content-Type"],"maxAgeSeconds":3600}]' "$page" "$before" >"$scratch/cors.json"
    gcloud storage buckets update "gs://$name" --cors-file="$scratch/cors.json"
  else
    echo "This bucket has browser (CORS) rules already. They were left as they are."
  fi
}

make_key() {
  if [ "$user" = none ]; then
    gcloud iam service-accounts create "$key" --project="$project" --display-name="$key" \
      --description="Mesa shares in $name/$folder"
  fi
  patiently gcloud storage buckets add-iam-policy-binding "gs://$name" \
    --member="serviceAccount:$email" --role=roles/storage.objectUser \
    --condition="expression=resource.name.startsWith(\"projects/_/buckets/$name/objects/$folder/\"),title=mesa-shares" >/dev/null
  pair=$(gcloud storage hmac create "$email" --project="$project" --format='value[separator=":"](metadata.accessId,secret)') ||
    stop "Google did not make the key, and says why above. A company can forbid this kind of key: ask whoever runs its Google Cloud. A service account can also have too many: delete old ones under Cloud Storage, Settings, Interoperability."
  case $pair in ?*:?*) ;; *) stop "Google made a key but did not show it. Delete it under Cloud Storage, Settings, Interoperability, then run this again." ;; esac
}

main() {
  finished=
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"; [ -n "$finished" ] || echo "It did not finish. It is safe to paste it again." >&2' EXIT
  project=$(gcloud config get-value project 2>/dev/null)
  case $project in
    '' | '(unset)') stop "no project is chosen. Run: gcloud config set project YOUR_PROJECT_ID, then paste this again." ;;
    *:*) stop "Mesa cannot make a key in $project, whose name has a colon. Choose another project." ;;
  esac
  email=$key@$project.iam.gserviceaccount.com
  pair=:
  find_bucket
  if [ "$make" != rule ]; then find_account; fi
  if [ "$make" = new ]; then make_bucket; fi
  if [ -n "$days" ] && [ "$make" != key ]; then make_delete_rule; fi
  if [ "$make" = new ] || [ "$make" = have ]; then make_browser_rule; fi
  if [ "$make" != rule ]; then make_key; fi
  if [ "$make" = key ]; then days=kept; fi
  printf '\nDone. Copy the next line into Mesa. It holds the key: paste it nowhere else.\n\n'
  printf 'mesa-bucket:gcs:%s:%s:%s:%s:%s:%s:end\n' "$name" "$region" "$folder" "$days" "$key" "$pair"
  finished=yes
}

main </dev/null
