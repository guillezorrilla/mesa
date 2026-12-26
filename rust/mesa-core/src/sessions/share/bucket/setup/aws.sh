# Runs with your own rights in your AWS account. It stops at the first error, is safe to run again,
# and never changes a bucket, a rule or a user that it did not make.
set -euo pipefail
export AWS_PAGER=''

stop() {
  finished=no
  printf '\nStopped: %s\n' "$*" >&2
  exit 1
}

# Reads with aws; says none when AWS answers with error $1, and stops on any other error.
read_or_none() {
  local none=$1 said errors=$scratch/errors
  shift
  if said=$(aws "$@" 2>"$errors"); then
    printf '%s' "$said"
  else
    case $(cat "$errors") in
      *"($none)"*) printf none ;;
      *'(403)'*) stop "$name belongs to someone else, or you may not open it." ;;
      *) stop "AWS answered: $(cat "$errors")" ;;
    esac
  fi
}

find_bucket() {
  account=$(aws sts get-caller-identity --query Account --output text)
  found=$(read_or_none 404 s3api head-bucket --bucket "$name" --expected-bucket-owner "$account" \
    --query BucketRegion --output text)
  if [ "$make" = new ]; then
    [ "$found" = none ] && return
    made=$(read_or_none NoSuchTagSet s3api get-bucket-tagging --bucket "$name" \
      --expected-bucket-owner "$account" --query "TagSet[?Key=='made-by'].Value" --output text)
    [ "$made" = mesa ] || stop "you already have a bucket named $name. Choose another name, or Use one I have."
    region=$found
  else
    [ "$found" != none ] || stop "you have no bucket named $name."
    region=$found
  fi
}

find_user() {
  user=$(read_or_none NoSuchEntity iam get-user --user-name "$key" \
    --query "User.Tags[?Key=='mesa-shares'].Value" --output text)
  [ "$user" = none ] && return
  [ "$user" = "$name/$folder" ] || stop "there is already a user named $key. Choose another name for the key."
  keys=$(aws iam list-access-keys --user-name "$key" --query 'length(AccessKeyMetadata)' --output text)
  [ "$keys" -lt 2 ] || stop "$key has two keys already, the most AWS allows. Delete the one you do not use, under IAM, Users, $key, then run this again."
}

make_bucket() {
  if [ "$found" = none ]; then
    if [ "$region" = us-east-1 ]; then
      aws s3api create-bucket --bucket "$name" --region "$region" >/dev/null
    else
      aws s3api create-bucket --bucket "$name" --region "$region" \
        --create-bucket-configuration "LocationConstraint=$region" >/dev/null
    fi
    aws s3api put-bucket-tagging --bucket "$name" --expected-bucket-owner "$account" \
      --tagging 'TagSet=[{Key=made-by,Value=mesa}]' ||
      stop "$name was made, but AWS did not take Mesa's mark on it. In Mesa, go back and choose Use one I have."
  fi
  aws s3api put-public-access-block --bucket "$name" --expected-bucket-owner "$account" \
    --public-access-block-configuration \
    BlockPublicAcls=true,IgnorePublicAcls=true,BlockPublicPolicy=true,RestrictPublicBuckets=true
}

# AWS keeps one set of rules, and writing it replaces it: only an empty set, or Mesa's own rule, is written.
make_delete_rule() {
  rules=$(read_or_none NoSuchLifecycleConfiguration s3api get-bucket-lifecycle-configuration \
    --bucket "$name" --expected-bucket-owner "$account" \
    --query "join(' ', [to_string(length(Rules)), Rules[0].ID || 'unnamed'])" --output text)
  if [ "$rules" = none ] || [ "$rules" = "1 mesa $folder" ]; then
    aws s3api put-bucket-lifecycle-configuration --bucket "$name" --expected-bucket-owner "$account" \
      --lifecycle-configuration "{\"Rules\":[{\"ID\":\"mesa $folder\",\"Status\":\"Enabled\",\"Filter\":{\"Prefix\":\"$folder/\"},\"Expiration\":{\"Days\":$days},\"NoncurrentVersionExpiration\":{\"NoncurrentDays\":1}}]}" >/dev/null
  else
    echo "This bucket has delete rules already. They were left as they are."
    days=left
  fi
}

make_browser_rule() {
  rules=$(read_or_none NoSuchCORSConfiguration s3api get-bucket-cors --bucket "$name" \
    --expected-bucket-owner "$account" --query 'length(CORSRules)' --output text)
  if [ "$rules" = none ]; then
    aws s3api put-bucket-cors --bucket "$name" --expected-bucket-owner "$account" \
      --cors-configuration "{\"CORSRules\":[{\"AllowedOrigins\":[\"$page\",\"$before\"],\"AllowedMethods\":[\"GET\"],\"MaxAgeSeconds\":3600}]}"
  else
    echo "This bucket has browser (CORS) rules already. They were left as they are."
  fi
}

make_key() {
  if [ "$user" = none ]; then
    aws iam create-user --user-name "$key" --tags "Key=mesa-shares,Value=$name/$folder" >/dev/null
  fi
  aws iam put-user-policy --user-name "$key" --policy-name mesa-shares --policy-document \
    "{\"Version\":\"2012-10-17\",\"Statement\":[{\"Effect\":\"Allow\",\"Action\":[\"s3:PutObject\",\"s3:GetObject\",\"s3:DeleteObject\"],\"Resource\":\"arn:aws:s3:::$name/$folder/*\"}]}"
  pair=$(aws iam create-access-key --user-name "$key" \
    --query "join(':', [AccessKey.AccessKeyId, AccessKey.SecretAccessKey])" --output text)
  case $pair in ?*:?*) ;; *) stop "AWS made a key but did not show it. Delete it under IAM, Users, $key, then run this again." ;; esac
}

main() {
  pair=: finished=
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"; [ -n "$finished" ] || echo "It did not finish. It is safe to paste it again." >&2' EXIT
  find_bucket
  export AWS_REGION="$region" AWS_DEFAULT_REGION="$region"
  if [ "$make" != rule ]; then find_user; fi
  if [ "$make" = new ]; then make_bucket; fi
  if [ -n "$days" ] && [ "$make" != key ]; then make_delete_rule; fi
  if [ "$make" = new ] || [ "$make" = have ]; then make_browser_rule; fi
  if [ "$make" != rule ]; then make_key; fi
  if [ "$make" = key ]; then days=kept; fi
  printf '\nDone. Copy the next line into Mesa. It holds the key: paste it nowhere else.\n\n'
  printf 'mesa-bucket:aws:%s:%s:%s:%s:%s:%s:end\n' "$name" "$region" "$folder" "$days" "$key" "$pair"
  finished=yes
}

main </dev/null
