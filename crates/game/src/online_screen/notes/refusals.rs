//! The ids of the sentences `oag_net::sentences` lists: the whole ones, and the parts of the
//! English between the values of those that carry some.

use oag_net::sentences as sent;

pub(super) const FIXED: &[(&str, &str)] = &[
    (sent::SOMEONES_SHIP_LACKED, "OAG_ONLINE_NO_SHIP"),
    (sent::LIST_TOO_LARGE, "OAG_ONLINE_SAY_LIST_TOO_LARGE"),
    (sent::MODS_DIFFER_HOST, "OAG_ONLINE_SAY_MODS_DIFFER_HOST"),
    (
        sent::MODS_DIFFER_SERVER,
        "OAG_ONLINE_SAY_MODS_DIFFER_SERVER",
    ),
    (sent::PRESSING_HOST, "OAG_ONLINE_SAY_PRESSING_HOST"),
    (sent::PRESSING_SERVER, "OAG_ONLINE_SAY_PRESSING_SERVER"),
    (sent::NOT_IN_A_ROOM, "OAG_ONLINE_SAY_NOT_IN_A_ROOM"),
    (sent::NO_ROOM, "OAG_ONLINE_SAY_NO_ROOM"),
    (sent::LEAVE_FIRST, "OAG_ONLINE_SAY_LEAVE_FIRST"),
    (sent::UNKNOWN_CIRCUIT, "OAG_ONLINE_SAY_UNKNOWN_CIRCUIT"),
    (sent::UNKNOWN_CLASS, "OAG_ONLINE_SAY_UNKNOWN_CLASS"),
    (sent::UNKNOWN_MODE, "OAG_ONLINE_SAY_UNKNOWN_MODE"),
    (
        sent::SINGLE_PLAYER_MODE,
        "OAG_ONLINE_SAY_SINGLE_PLAYER_MODE",
    ),
    (
        sent::UNKNOWN_ELIMINATOR_RULES,
        "OAG_ONLINE_SAY_UNKNOWN_ELIMINATOR_RULES",
    ),
    (sent::UNKNOWN_TEAM, "OAG_ONLINE_SAY_UNKNOWN_TEAM"),
    (sent::CANNOT_SEND_THAT, "OAG_ONLINE_SAY_CANNOT_SEND_THAT"),
    (sent::TITLE_NOT_SAID, "OAG_ONLINE_SAY_TITLE_NOT_SAID"),
    (sent::TITLE_NOT_RACED, "OAG_ONLINE_SAY_TITLE_NOT_RACED"),
    (
        sent::MOD_LIST_UNREADABLE,
        "OAG_ONLINE_SAY_MOD_LIST_UNREADABLE",
    ),
    (
        sent::TOURNAMENT_CIRCUITS,
        "OAG_ONLINE_SAY_TOURNAMENT_CIRCUITS",
    ),
    (sent::TOO_MANY_JOINING, "OAG_ONLINE_SAY_TOO_MANY_JOINING"),
    (
        sent::CHECKING_YOUR_PORT,
        "OAG_ONLINE_SAY_CHECKING_YOUR_PORT",
    ),
    (sent::OFFER_UNSIGNED, "OAG_ONLINE_SAY_OFFER_UNSIGNED"),
    (sent::CHECKING_OTHERS, "OAG_ONLINE_SAY_CHECKING_OTHERS"),
    (sent::CHECK_FAILED, "OAG_ONLINE_SAY_CHECK_FAILED"),
    (
        sent::EXPECTED_LOBBY_HELLO,
        "OAG_ONLINE_SAY_EXPECTED_LOBBY_HELLO",
    ),
    (sent::THIS_IS_THE_LOBBY, "OAG_ONLINE_SAY_THIS_IS_THE_LOBBY"),
    (sent::NO_HOSTED_RACE, "OAG_ONLINE_SAY_NO_HOSTED_RACE"),
    (sent::RACE_LONG_OVER, "OAG_ONLINE_SAY_RACE_LONG_OVER"),
    (sent::NO_SEAT_IN_IT, "OAG_ONLINE_SAY_NO_SEAT_IN_IT"),
    (sent::HOSTS_OWN_SEAT, "OAG_ONLINE_SAY_HOSTS_OWN_SEAT"),
    (sent::ONE_REPORT, "OAG_ONLINE_SAY_ONE_REPORT"),
    (sent::OTHER_REPORTS, "OAG_ONLINE_SAY_OTHER_REPORTS"),
    (sent::NO_REPORT_PART, "OAG_ONLINE_SAY_NO_REPORT_PART"),
    (
        sent::PARTS_OUT_OF_ORDER,
        "OAG_ONLINE_SAY_PARTS_OUT_OF_ORDER",
    ),
    (
        sent::LONGER_THAN_THE_RACE,
        "OAG_ONLINE_SAY_LONGER_THAN_THE_RACE",
    ),
    (sent::JUDGING_OTHERS, "OAG_ONLINE_SAY_JUDGING_OTHERS"),
    (
        sent::CHECKPOINT_UNSIGNED,
        "OAG_ONLINE_SAY_CHECKPOINT_UNSIGNED",
    ),
    (sent::RECORDS_END_EARLY, "OAG_ONLINE_SAY_RECORDS_END_EARLY"),
    (sent::RECORDS_UNSIGNED, "OAG_ONLINE_SAY_RECORDS_UNSIGNED"),
    (sent::INPUT_IS_A_REPEAT, "OAG_ONLINE_SAY_INPUT_IS_A_REPEAT"),
    (sent::HOST_LACKS_SHIP, "OAG_ONLINE_SAY_HOST_LACKS_SHIP"),
    (sent::HOST_STARTED, "OAG_ONLINE_SAY_HOST_STARTED"),
    (sent::RACE_STARTED, "OAG_ONLINE_SAY_RACE_STARTED"),
    (sent::NOT_NAMED, "OAG_ONLINE_SAY_NOT_NAMED"),
    (sent::EVERY_SEAT_TAKEN, "OAG_ONLINE_SAY_EVERY_SEAT_TAKEN"),
    (sent::TOURNAMENT_ONLY, "OAG_ONLINE_SAY_TOURNAMENT_ONLY"),
    (sent::THREAD_STOPPED, "OAG_ONLINE_SAY_THREAD_STOPPED"),
    (
        sent::HOST_STOPPED_SENDING,
        "OAG_ONLINE_SAY_HOST_STOPPED_SENDING",
    ),
    (sent::NOT_AN_ANSWER, "OAG_ONLINE_SAY_NOT_AN_ANSWER"),
    (sent::NOT_AN_OFFER, "OAG_ONLINE_SAY_NOT_AN_OFFER"),
    (sent::UNASKED_MOD, "OAG_ONLINE_SAY_UNASKED_MOD"),
    (sent::MOD_TOO_LARGE, "OAG_ONLINE_SAY_MOD_TOO_LARGE"),
    (sent::MOD_LEFT_OUT, "OAG_ONLINE_SAY_MOD_LEFT_OUT"),
    (sent::MODS_TOO_LARGE, "OAG_ONLINE_SAY_MODS_TOO_LARGE"),
    (sent::WRONG_PACKAGE, "OAG_ONLINE_SAY_WRONG_PACKAGE"),
    (
        sent::PACKAGE_OUT_OF_ORDER,
        "OAG_ONLINE_SAY_PACKAGE_OUT_OF_ORDER",
    ),
    (sent::PACKAGE_TOO_LONG, "OAG_ONLINE_SAY_PACKAGE_TOO_LONG"),
    (sent::NOT_OFFERED_MOD, "OAG_ONLINE_SAY_NOT_OFFERED_MOD"),
    (sent::OTHER_BYTES, "OAG_ONLINE_SAY_OTHER_BYTES"),
    (sent::OTHER_FILES, "OAG_ONLINE_SAY_OTHER_FILES"),
    (sent::NOT_AS_SAID, "OAG_ONLINE_SAY_NOT_AS_SAID"),
    (sent::NOT_SENDABLE, "OAG_ONLINE_SAY_NOT_SENDABLE"),
    (sent::NOT_NETWORK, "OAG_ONLINE_SAY_NOT_NETWORK"),
    (sent::NEEDS_OTHER_GAME, "OAG_ONLINE_SAY_NEEDS_OTHER_GAME"),
];

pub(super) const FILLED: &[(&[&str], &str)] = &[
    (
        &["", " doesn't have your ship"],
        "OAG_ONLINE_SAY_LACKS_YOUR_SHIP",
    ),
    (
        &[
            "you have another version of the host's mods: ",
            "; you do not have the host's mods: ",
            "",
        ],
        "OAG_ONLINE_SAY_OTHER_VERSION_AND_LACKED",
    ),
    (
        &[
            "your race starts at state ",
            " and the server's at ",
            ": different content or options",
        ],
        "OAG_ONLINE_SAY_START_STATE_DIFFERS",
    ),
    (
        &["you have another version of the host's mods: ", ""],
        "OAG_ONLINE_SAY_OTHER_VERSION",
    ),
    (
        &["this lobby lists ", " player-hosted games already"],
        "OAG_ONLINE_SAY_HOSTED_GAMES_FULL",
    ),
    (
        &["", " games are hosted from your address already"],
        "OAG_ONLINE_SAY_HOSTED_FROM_ADDRESS",
    ),
    (
        &["", " parts is more than the race can have run"],
        "OAG_ONLINE_SAY_TOO_MANY_PARTS",
    ),
    (
        &["this server speaks protocol ", ", you speak ", ""],
        "OAG_ONLINE_SAY_SERVER_PROTOCOL",
    ),
    (
        &["", " connections from your address already"],
        "OAG_ONLINE_SAY_CONNECTIONS_FROM_ADDRESS",
    ),
    (
        &["this host speaks protocol ", ", you speak ", ""],
        "OAG_ONLINE_SAY_HOST_PROTOCOL",
    ),
    (
        &["this lobby holds ", " connections already"],
        "OAG_ONLINE_SAY_CONNECTIONS_HELD",
    ),
    (
        &["the server races ", " and this source is ", ""],
        "OAG_ONLINE_SAY_OTHER_TITLE",
    ),
    (
        &["the host could not load the race: ", ""],
        "OAG_ONLINE_SAY_COULD_NOT_LOAD",
    ),
    (
        &["you do not have the host's mods: ", ""],
        "OAG_ONLINE_SAY_LACKED_MODS",
    ),
    (
        &["you may not host on this lobby: ", ""],
        "OAG_ONLINE_SAY_MAY_NOT_HOST",
    ),
    (
        &["the host's mods are refused: ", ""],
        "OAG_ONLINE_SAY_MODS_REFUSED",
    ),
    (
        &["one hosting request every ", " s"],
        "OAG_ONLINE_SAY_HOST_ASK_INTERVAL",
    ),
    (
        &["you may not use this lobby: ", ""],
        "OAG_ONLINE_SAY_MAY_NOT_USE",
    ),
    (
        &["the server ended the race: ", ""],
        "OAG_ONLINE_SAY_SERVER_ENDED",
    ),
    (
        &["your report was refused: ", ""],
        "OAG_ONLINE_SAY_REPORT_REFUSED",
    ),
    (
        &["the connection closed: ", ""],
        "OAG_ONLINE_SAY_CONNECTION_CLOSED",
    ),
    (
        &["expected a hello, got ", ""],
        "OAG_ONLINE_SAY_EXPECTED_HELLO",
    ),
    (
        &["the host went away: ", ""],
        "OAG_ONLINE_SAY_HOST_WENT_AWAY",
    ),
    (&["refused: ", ""], "OAG_ONLINE_SAY_REFUSED"),
];

/// The sentences whose values are sentences themselves.
pub(super) const NESTED: &[&str] = &[
    "OAG_ONLINE_SAY_MAY_NOT_HOST",
    "OAG_ONLINE_SAY_MAY_NOT_USE",
    "OAG_ONLINE_SAY_REPORT_REFUSED",
    "OAG_ONLINE_SAY_COULD_NOT_LOAD",
    "OAG_ONLINE_SAY_REFUSED",
    "OAG_ONLINE_SAY_SERVER_ENDED",
    "OAG_ONLINE_SAY_CONNECTION_CLOSED",
    "OAG_ONLINE_SAY_MODS_REFUSED",
    "OAG_ONLINE_SAY_HOST_WENT_AWAY",
];
