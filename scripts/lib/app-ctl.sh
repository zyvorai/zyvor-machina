#!/usr/bin/env bash
# Copyright 2027 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

# `machinactl app`: containers the controller keeps running across hosts. Uses np_api, np_die, np_need,
# np_read_file and np_uri from netpol-ctl.sh, and always talks to the controller.

app_usage() {
    cat <<'USAGE'
Usage: machinactl app <command>

  apply -f FILE|-              Create the app, or change it (YAML or JSON)
  get [NAME] [--project P]     List apps, or show one and its copies
      [-o json]
  delete NAME [--project P]    Remove the app and its containers
USAGE
}

app_main() {
    local sub="${1:-}"
    shift || true
    case "$sub" in
        apply|get|delete) np_need ;;
        *) app_usage; [[ -z "$sub" || "$sub" == help || "$sub" == -h || "$sub" == --help ]] && return 0; return 1 ;;
    esac
    local file="" name="" project="default" format="table" out
    while [[ $# -gt 0 ]]; do
        case "$1" in
            -f|--file) file="${2:-}"; shift 2 || np_die "$1 needs a value" ;;
            --project) project="${2:-}"; shift 2 || np_die "$1 needs a value" ;;
            -o) format="${2:-}"; shift 2 || np_die "$1 needs a value" ;;
            -*) np_die "unknown option $1" ;;
            *) name="$1"; shift ;;
        esac
    done
    case "$sub" in
        apply)
            local body
            body=$(np_read_file "$file")
            out=$(np_api POST /apps/apply -H 'Content-Type: application/yaml' --data-binary "$body") || exit 1
            jq -r '"\(.project)/\(.name): \(.replicas) wanted (version \(.generation))"' <<<"$out"
            ;;
        get)
            if [[ -z "$name" ]]; then
                out=$(np_api GET /apps) || exit 1
                [[ "$format" == json ]] && { jq . <<<"$out"; return; }
                jq -r '(["PROJECT","NAME","RUNNING","IMAGE","STATUS"]), (.[] | [.project, .name, "\(.running)/\(.replicas)", .image, .status]) | @tsv' <<<"$out" | column -t -s $'\t'
            else
                out=$(np_api GET "/apps/$(np_uri "$project")/$(np_uri "$name")") || exit 1
                [[ "$format" == json ]] && { jq . <<<"$out"; return; }
                jq -r '"\(.project)/\(.name)  \(.running)/\(.replicas) running  version \(.generation)  \(.status)"' <<<"$out"
                jq -r '(["HOST","STATE","STARTS","IMAGE","ERROR"]), (.copies[] | [.host, .state, (.attempts|tostring), .image, .error]) | @tsv' <<<"$out" | column -t -s $'\t'
            fi
            ;;
        delete)
            [[ -n "$name" ]] || np_die "which app? machinactl app delete NAME [--project P]"
            np_api DELETE "/apps/$(np_uri "$project")/$(np_uri "$name")" >/dev/null || exit 1
            echo "$project/$name deleted"
            ;;
    esac
}
