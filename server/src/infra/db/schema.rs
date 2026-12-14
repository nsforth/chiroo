// @generated automatically by Diesel CLI.

diesel::table! {
    banners (id) {
        id -> Uuid,
        kind -> Text,
        title -> Text,
        body -> Text,
        link -> Nullable<Text>,
        link_title -> Nullable<Text>,
        icon -> Nullable<Text>,
        sticky -> Bool,
        duration -> Nullable<Int4>,
        starts_at -> Nullable<Timestamptz>,
        ends_at -> Nullable<Timestamptz>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    chats (id) {
        id -> Uuid,
        title -> Nullable<Varchar>,
        owner -> Uuid,
        public -> Bool,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    document_data (document_id) {
        document_id -> Text,
        data -> Bytea,
    }
}

diesel::table! {
    documents (id) {
        id -> Text,
        kb_id -> Uuid,
        title -> Text,
        url -> Text,
        version -> Text,
        mime_type -> Text,
        metadata -> Json,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    knowledge_bases (id) {
        id -> Uuid,
        name -> Text,
        description -> Text,
        public -> Bool,
        metadata -> Json,
        language -> Nullable<Text>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
        indexes -> Nullable<Json>,
        acl -> Bool,
    }
}

diesel::table! {
    rounds (id) {
        id -> Uuid,
        scenario_id -> Uuid,
        idx -> Int4,
        message -> Json,
        sources -> Json,
        hidden -> Bool,
        created_at -> Timestamptz,
        token_usage -> Nullable<Json>,
    }
}

diesel::table! {
    scenarios (id) {
        id -> Uuid,
        chat_id -> Uuid,
        name -> Varchar,
        #[max_length = 20]
        status -> Varchar,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
        token_usage -> Nullable<Json>,
    }
}

diesel::table! {
    sessions (id) {
        id -> Uuid,
        user_id -> Uuid,
        provider_sid -> Text,
        access_token -> Bytea,
        refresh_token -> Bytea,
        cookie_token_hash -> Text,
        created_at -> Timestamptz,
        expires_at -> Timestamptz,
    }
}

diesel::table! {
    suggestions (id) {
        id -> Uuid,
        title -> Text,
        scenario -> Text,
        prompt -> Text,
        explanation -> Text,
        enabled -> Bool,
        starts_at -> Nullable<Timestamptz>,
        ends_at -> Nullable<Timestamptz>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    users (id) {
        id -> Uuid,
        sso_id -> Text,
        sso_provider -> Text,
        name -> Nullable<Text>,
        username -> Text,
        email -> Nullable<Text>,
        avatar_url -> Nullable<Text>,
        admin -> Bool,
        locked -> Bool,
        created_at -> Timestamptz,
        last_login_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    votes (chat_id, scenario_id) {
        chat_id -> Uuid,
        scenario_id -> Uuid,
        is_upvoted -> Bool,
        created_at -> Timestamptz,
    }
}

diesel::joinable!(document_data -> documents (document_id));
diesel::joinable!(documents -> knowledge_bases (kb_id));
diesel::joinable!(rounds -> scenarios (scenario_id));
diesel::joinable!(scenarios -> chats (chat_id));
diesel::joinable!(sessions -> users (user_id));
diesel::joinable!(votes -> chats (chat_id));
diesel::joinable!(votes -> scenarios (scenario_id));

diesel::allow_tables_to_appear_in_same_query!(
    chats,
    document_data,
    documents,
    knowledge_bases,
    rounds,
    scenarios,
    sessions,
    users,
    votes,
);
