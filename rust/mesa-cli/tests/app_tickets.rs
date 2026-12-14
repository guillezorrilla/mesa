//! The app cases of `mesa tickets` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn tickets_assign_help() {
    case("tickets-assign-help", &["tickets", "assign", "--help"], 0);
}

#[test]
fn tickets_assign_json() {
    case(
        "tickets-assign-json",
        &["tickets", "assign", "x", "--json"],
        2,
    );
}

#[test]
fn tickets_boards_help() {
    case("tickets-boards-help", &["tickets", "boards", "--help"], 0);
}

#[test]
fn tickets_boards_json() {
    case("tickets-boards-json", &["tickets", "boards", "--json"], 3);
}

#[test]
fn tickets_boards_not_connected_json() {
    case(
        "tickets-boards-not-connected-json",
        &["tickets", "boards", "--json"],
        3,
    );
}

#[test]
fn tickets_defaults_help() {
    case(
        "tickets-defaults-help",
        &["tickets", "defaults", "--help"],
        0,
    );
}

#[test]
fn tickets_defaults_json() {
    case(
        "tickets-defaults-json",
        &["tickets", "defaults", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn tickets_defaults_text() {
    case(
        "tickets-defaults-text",
        &["tickets", "defaults", "lantern-cove"],
        0,
    );
}

#[test]
fn tickets_fields_help() {
    case("tickets-fields-help", &["tickets", "fields", "--help"], 0);
}

#[test]
fn tickets_fields_json() {
    case("tickets-fields-json", &["tickets", "fields", "--json"], 3);
}

#[test]
fn tickets_fields_set_help() {
    case(
        "tickets-fields-set-help",
        &["tickets", "fields", "set", "--help"],
        0,
    );
}

#[test]
fn tickets_fields_set_json() {
    case(
        "tickets-fields-set-json",
        &["tickets", "fields", "set", "--json"],
        2,
    );
}

#[test]
fn tickets_filters_help() {
    case("tickets-filters-help", &["tickets", "filters", "--help"], 0);
}

#[test]
fn tickets_filters_json() {
    case("tickets-filters-json", &["tickets", "filters", "--json"], 3);
}

#[test]
fn tickets_follow_help() {
    case("tickets-follow-help", &["tickets", "follow", "--help"], 0);
}

#[test]
fn tickets_follow_json() {
    case(
        "tickets-follow-json",
        &["tickets", "follow", "lantern-cove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_follow_unknown_view_json() {
    case(
        "tickets-follow-unknown-view-json",
        &["tickets", "follow", "lantern-cove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_help() {
    case("tickets-help", &["tickets", "--help"], 0);
}

#[test]
fn tickets_json() {
    case("tickets-json", &["tickets", "lantern-cove", "--json"], 0);
}

#[test]
fn tickets_locations_help() {
    case(
        "tickets-locations-help",
        &["tickets", "locations", "--help"],
        0,
    );
}

#[test]
fn tickets_locations_json() {
    case(
        "tickets-locations-json",
        &["tickets", "locations", "--json"],
        3,
    );
}

#[test]
fn tickets_locations_text() {
    case("tickets-locations-text", &["tickets", "locations"], 3);
}

#[test]
fn tickets_preview_board_bad_json() {
    case(
        "tickets-preview-board-bad-json",
        &["tickets", "preview", "--board", "1.5", "--json"],
        2,
    );
}

#[test]
fn tickets_preview_board_octal_json() {
    case(
        "tickets-preview-board-octal-json",
        &[
            "tickets",
            "preview",
            "--provider",
            "jira",
            "--board",
            "0o17",
            "--json",
        ],
        3,
    );
}

#[test]
fn tickets_preview_clickup_json() {
    case(
        "tickets-preview-clickup-json",
        &[
            "tickets",
            "preview",
            "--provider",
            "clickup",
            "--list",
            "l1",
            "--json",
        ],
        3,
    );
}

#[test]
fn tickets_preview_help() {
    case("tickets-preview-help", &["tickets", "preview", "--help"], 0);
}

#[test]
fn tickets_preview_json() {
    case("tickets-preview-json", &["tickets", "preview", "--json"], 3);
}

#[test]
fn tickets_preview_linear_none_json() {
    case(
        "tickets-preview-linear-none-json",
        &["tickets", "preview", "--provider", "linear", "--json"],
        2,
    );
}

#[test]
fn tickets_preview_provider_bad_json() {
    case(
        "tickets-preview-provider-bad-json",
        &["tickets", "preview", "--provider", "gitlab", "--json"],
        2,
    );
}

#[test]
fn tickets_preview_sprint_bad_json() {
    case(
        "tickets-preview-sprint-bad-json",
        &["tickets", "preview", "--sprint", "later", "--json"],
        2,
    );
}

#[test]
fn tickets_progress_help() {
    case(
        "tickets-progress-help",
        &["tickets", "progress", "--help"],
        0,
    );
}

#[test]
fn tickets_progress_json() {
    case(
        "tickets-progress-json",
        &["tickets", "progress", "x", "--json"],
        2,
    );
}

#[test]
fn tickets_prompt_help() {
    case("tickets-prompt-help", &["tickets", "prompt", "--help"], 0);
}

#[test]
fn tickets_prompt_json() {
    case("tickets-prompt-json", &["tickets", "prompt", "--json"], 2);
}

#[test]
fn tickets_repo_bad_json() {
    case(
        "tickets-repo-bad-json",
        &["tickets", "repo", "nope", "--json"],
        2,
    );
}

#[test]
fn tickets_repo_help() {
    case("tickets-repo-help", &["tickets", "repo", "--help"], 0);
}

#[test]
fn tickets_repo_json() {
    case("tickets-repo-json", &["tickets", "repo", "x", "--json"], 2);
}

#[test]
fn tickets_repo_text() {
    case("tickets-repo-text", &["tickets", "repo", "a/b/c"], 2);
}

#[test]
fn tickets_repos_help() {
    case("tickets-repos-help", &["tickets", "repos", "--help"], 0);
}

#[test]
fn tickets_repos_json() {
    case("tickets-repos-json", &["tickets", "repos", "--json"], 3);
}

#[test]
fn tickets_repos_not_connected_json() {
    case(
        "tickets-repos-not-connected-json",
        &["tickets", "repos", "--json"],
        3,
    );
}

#[test]
fn tickets_saved_views_help() {
    case(
        "tickets-saved-views-help",
        &["tickets", "saved-views", "--help"],
        0,
    );
}

#[test]
fn tickets_saved_views_json() {
    case(
        "tickets-saved-views-json",
        &["tickets", "saved-views", "--json"],
        3,
    );
}

#[test]
fn tickets_saved_views_text() {
    case("tickets-saved-views-text", &["tickets", "saved-views"], 3);
}

#[test]
fn tickets_show_bad_key_json() {
    case(
        "tickets-show-bad-key-json",
        &["tickets", "show", "jira:1x", "--json"],
        2,
    );
}

#[test]
fn tickets_show_help() {
    case("tickets-show-help", &["tickets", "show", "--help"], 0);
}

#[test]
fn tickets_show_json() {
    case("tickets-show-json", &["tickets", "show", "x", "--json"], 2);
}

#[test]
fn tickets_show_key_text() {
    case("tickets-show-key-text", &["tickets", "show", "LC12"], 2);
}

#[test]
fn tickets_show_linear_bad_key_json() {
    case(
        "tickets-show-linear-bad-key-json",
        &["tickets", "show", "linear:HAR", "--json"],
        2,
    );
}

#[test]
fn tickets_team_help() {
    case("tickets-team-help", &["tickets", "team", "--help"], 0);
}

#[test]
fn tickets_team_json() {
    case("tickets-team-json", &["tickets", "team", "x", "--json"], 3);
}

#[test]
fn tickets_team_not_connected_text() {
    case(
        "tickets-team-not-connected-text",
        &["tickets", "team", "ENG"],
        3,
    );
}

#[test]
fn tickets_teams_help() {
    case("tickets-teams-help", &["tickets", "teams", "--help"], 0);
}

#[test]
fn tickets_teams_json() {
    case("tickets-teams-json", &["tickets", "teams", "--json"], 3);
}

#[test]
fn tickets_teams_not_connected_text() {
    case("tickets-teams-not-connected-text", &["tickets", "teams"], 3);
}

#[test]
fn tickets_text() {
    case("tickets-text", &["tickets", "lantern-cove"], 0);
}

#[test]
fn tickets_tracker_help() {
    case("tickets-tracker-help", &["tickets", "tracker", "--help"], 0);
}

#[test]
fn tickets_tracker_json() {
    case(
        "tickets-tracker-json",
        &["tickets", "tracker", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn tickets_tracker_text() {
    case(
        "tickets-tracker-text",
        &["tickets", "tracker", "lantern-cove"],
        0,
    );
}

#[test]
fn tickets_tracker_unknown_json() {
    case(
        "tickets-tracker-unknown-json",
        &["tickets", "tracker", "nope", "--json"],
        3,
    );
}

#[test]
fn tickets_unfollow_help() {
    case(
        "tickets-unfollow-help",
        &["tickets", "unfollow", "--help"],
        0,
    );
}

#[test]
fn tickets_unfollow_json() {
    case(
        "tickets-unfollow-json",
        &["tickets", "unfollow", "lantern-cove", "x", "--json"],
        0,
    );
}

#[test]
fn tickets_unfollow_text() {
    case(
        "tickets-unfollow-text",
        &["tickets", "unfollow", "lantern-cove", "x"],
        0,
    );
}

#[test]
fn tickets_unknown_json() {
    case("tickets-unknown-json", &["tickets", "nope", "--json"], 3);
}

#[test]
fn tickets_views_add_board_bad_binary_json() {
    case(
        "tickets-views-add-board-bad-binary-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "jira",
            "--board",
            "0b2",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_board_hex_json() {
    case(
        "tickets-views-add-board-hex-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "jira",
            "--board",
            "0x1F",
            "--json",
        ],
        3,
    );
}

#[test]
fn tickets_views_add_clickup_mismatch_json() {
    case(
        "tickets-views-add-clickup-mismatch-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "clickup",
            "--list",
            "https://app.clickup.com/9/v/f/f1",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_clickup_none_json() {
    case(
        "tickets-views-add-clickup-none-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "clickup",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_help() {
    case(
        "tickets-views-add-help",
        &["tickets", "views", "add", "--help"],
        0,
    );
}

#[test]
fn tickets_views_add_json() {
    case(
        "tickets-views-add-json",
        &["tickets", "views", "add", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_add_linear_bad_cycle_json() {
    case(
        "tickets-views-add-linear-bad-cycle-json",
        &[
            "tickets",
            "views",
            "add",
            "V",
            "--provider",
            "linear",
            "--team",
            "ENG",
            "--cycle",
            "later",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_linear_two_json() {
    case(
        "tickets-views-add-linear-two-json",
        &[
            "tickets",
            "views",
            "add",
            "V",
            "--provider",
            "linear",
            "--team",
            "ENG",
            "--linear-project",
            "p1",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_other_flag_json() {
    case(
        "tickets-views-add-other-flag-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "github",
            "--board",
            "1",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_help() {
    case("tickets-views-help", &["tickets", "views", "--help"], 0);
}

#[test]
fn tickets_views_json() {
    case("tickets-views-json", &["tickets", "views", "--json"], 0);
}

#[test]
fn tickets_views_remove_help() {
    case(
        "tickets-views-remove-help",
        &["tickets", "views", "remove", "--help"],
        0,
    );
}

#[test]
fn tickets_views_remove_json() {
    case(
        "tickets-views-remove-json",
        &["tickets", "views", "remove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_remove_unknown_json() {
    case(
        "tickets-views-remove-unknown-json",
        &["tickets", "views", "remove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_rename_help() {
    case(
        "tickets-views-rename-help",
        &["tickets", "views", "rename", "--help"],
        0,
    );
}

#[test]
fn tickets_views_rename_json() {
    case(
        "tickets-views-rename-json",
        &["tickets", "views", "rename", "x", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_rename_unknown_json() {
    case(
        "tickets-views-rename-unknown-json",
        &["tickets", "views", "rename", "x", "y", "--json"],
        3,
    );
}

#[test]
fn tickets_views_text() {
    case("tickets-views-text", &["tickets", "views"], 0);
}
