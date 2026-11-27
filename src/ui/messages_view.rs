use super::*;
use iced::widget::{button, column, container, horizontal_space, row, text, text_input, Space};
use crate::api::{ConversationItem, DirectMessageItem};

async fn api_fetch_conversations() -> Result<Vec<ConversationItem>> {
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    api.fetch_conversations(&access, 30).await
}

async fn api_fetch_messages(conversation_id: String) -> Result<Vec<DirectMessageItem>> {
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    api.fetch_conversation_messages(&access, &conversation_id, 50).await
}

async fn api_send_message(conversation_id: String, content: String) -> Result<DirectMessageItem> {
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    if !conversation_id.is_empty() && !conversation_id.starts_with("user:") {
        if let Ok(check) = api.can_send_message(&access, &conversation_id).await {
            if !check.is_send_allowed {
                let reason = check.reason.unwrap_or_else(|| "Cannot send message to this conversation.".to_string());
                anyhow::bail!("{reason}");
            }
        }
    }
    api.send_direct_message(&access, &conversation_id, &content).await
}

pub fn format_message_timestamp(ts: Option<&str>) -> &str {
    match ts {
        Some(s) => {
            if let Some(time) = s.split('T').nth(1) {
                time.get(..5).unwrap_or(time)
            } else {
                s
            }
        }
        None => "",
    }
}

async fn api_start_conversation(recipient_id: i64, content: String) -> Result<DirectMessageItem> {
    let (api, _, auth) = make_api().await?;
    let access = auth.access().await?;
    if let Ok(check) = api.can_send_message(&access, &recipient_id.to_string()).await {
        if !check.is_send_allowed {
            let reason = check.reason.unwrap_or_else(|| "This user has direct messages disabled or restricts incoming messages.".to_string());
            anyhow::bail!("{reason}");
        }
    }
    let conv = api.start_conversation(&access, recipient_id, &content).await?;
    let me = api.me(&access).await.ok();
    let my_id = me.as_ref().map(|m| m.id).unwrap_or(0);
    let my_name = me.map(|m| m.username).unwrap_or_default();
    Ok(DirectMessageItem {
        urn: conv.id.clone(),
        content,
        sender: Some(crate::api::DirectMessageSender {
            id: my_id,
            urn: format!("soundcloud:users:{my_id}"),
            username: my_name,
            avatar_url: None,
        }),
        sent_at: Some("Just now".to_string()),
    })
}

async fn api_mark_read(conversation_id: String) -> Result<()> {
    let (api, _, auth) = make_api().await?;
    if let Ok(access) = auth.access().await {
        let _ = api.mark_conversation_read(&access, &conversation_id).await;
    }
    Ok(())
}

impl App {
    pub(super) fn view_messages_chip(&self) -> Element<'_, Message> {
        let has_unread = self.unread_messages_count > 0;
        let is_messages_tab = self.tab == Tab::Messages;
        let label = if has_unread {
            format!("Direct Messages ({})", self.unread_messages_count)
        } else {
            "Direct Messages".to_string()
        };
        let glyph = text(icons::ENVELOPE).font(FA_SOLID).size(15).style(move |_| {
            t_color(if is_messages_tab || has_unread {
                design_system::ACCENT_ORANGE
            } else {
                design_system::TEXT_SECONDARY
            })
        });
        header_tooltip(
            button(container(glyph).center_x(32).center_y(32))
                .on_press(Message::OpenMessages)
                .padding(0)
                .style(move |_, status| {
                    design_system::circle_ctrl_btn_style(true, is_messages_tab || has_unread, status)
                }),
            label,
        )
    }

    pub(super) fn load_conversations(&mut self) -> Task<Message> {
        if !self.state.authenticated {
            return Task::none();
        }
        self.conversations_loading = true;
        self.conversations_error = None;
        Task::perform(api_fetch_conversations(), |res| {
            Message::ConversationsLoaded(res.map_err(|e| e.to_string()))
        })
    }

    pub(super) fn accept_conversations(
        &mut self,
        res: Result<Vec<ConversationItem>, String>,
    ) -> Task<Message> {
        self.conversations_loading = false;
        match res {
            Ok(list) => {
                self.unread_messages_count = list.iter().filter(|c| c.unread).count();
                self.conversations = list;
                if self.selected_conversation_id.is_none() {
                    if let Some(first) = self.conversations.first() {
                        let id = first.id.clone();
                        return self.select_conversation(id);
                    }
                }
                Task::none()
            }
            Err(e) => {
                crate::log!("load conversations error: {e}");
                self.conversations_error = Some(e);
                Task::none()
            }
        }
    }

    pub(super) fn select_conversation(&mut self, id: String) -> Task<Message> {
        self.selected_conversation_id = Some(id.clone());
        self.active_messages_loading = true;
        self.active_messages_error = None;
        self.active_messages.clear();

        // Mark local unread as read immediately
        if let Some(conv) = self.conversations.iter_mut().find(|c| c.id == id) {
            if conv.unread {
                conv.unread = false;
                self.unread_messages_count = self.unread_messages_count.saturating_sub(1);
            }
        }

        let mark_id = id.clone();
        let fetch_id = id.clone();

        Task::batch([
            Task::perform(api_mark_read(mark_id), |_| Message::Noop),
            Task::perform(api_fetch_messages(fetch_id), move |res| {
                Message::ConversationMessagesLoaded(id.clone(), res.map_err(|e| e.to_string()))
            }),
        ])
    }

    pub(super) fn accept_conversation_messages(
        &mut self,
        id: String,
        res: Result<Vec<DirectMessageItem>, String>,
    ) -> Task<Message> {
        if self.selected_conversation_id.as_deref() != Some(&id) {
            return Task::none();
        }
        self.active_messages_loading = false;
        match res {
            Ok(mut msgs) => {
                msgs.sort_by(|a, b| match (&a.sent_at, &b.sent_at) {
                    (Some(x), Some(y)) => x.cmp(y),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                });
                self.active_messages = msgs;
                Task::none()
            }
            Err(e) => {
                crate::log!("load messages for {id} error: {e}");
                self.active_messages_error = Some(e);
                Task::none()
            }
        }
    }

    pub(super) fn send_active_message(&mut self) -> Task<Message> {
        let text = self.message_input.trim().to_string();
        if text.is_empty() || self.sending_message {
            return Task::none();
        }
        let Some(conv_id) = self.selected_conversation_id.clone() else {
            return Task::none();
        };

        self.sending_message = true;
        if let Some(user_id_str) = conv_id.strip_prefix("user:") {
            if let Ok(recipient_id) = user_id_str.parse::<i64>() {
                return Task::perform(api_start_conversation(recipient_id, text), |res| {
                    Message::MessageSent(res.map_err(|e| e.to_string()))
                });
            }
        }
        Task::perform(api_send_message(conv_id, text), |res| {
            Message::MessageSent(res.map_err(|e| e.to_string()))
        })
    }

    pub(super) fn accept_message_sent(
        &mut self,
        res: Result<DirectMessageItem, String>,
    ) -> Task<Message> {
        self.sending_message = false;
        match res {
            Ok(msg) => {
                self.message_input.clear();
                let current_id = self.selected_conversation_id.clone().unwrap_or_default();
                // If it was a user:id conversation stub, update its ID once confirmed
                if current_id.starts_with("user:") && !msg.urn.is_empty() && !msg.urn.starts_with("user:") {
                    if let Some(conv) = self.conversations.iter_mut().find(|c| c.id == current_id) {
                        conv.id = msg.urn.clone();
                    }
                    self.selected_conversation_id = Some(msg.urn.clone());
                }
                // Update conversation's last message in the left sidebar list
                if let Some(conv_id) = &self.selected_conversation_id {
                    if let Some(conv) = self.conversations.iter_mut().find(|c| &c.id == conv_id) {
                        conv.last_message = Some(crate::api::ConversationLastMessage {
                            content: msg.content.clone(),
                            sender_urn: msg.sender.as_ref().map(|s| s.urn.clone()),
                            sent_at: msg.sent_at.clone(),
                        });
                    }
                }
                self.active_messages.push(msg);
                Task::none()
            }
            Err(e) => {
                crate::log!("send message failed: {e}");
                self.show_toast(format!("Failed to send: {e}"), ToastKind::Error);
                Task::none()
            }
        }
    }

    pub(super) fn start_conversation_with_user(&mut self, user_id: i64) -> Task<Message> {
        if user_id <= 0 {
            return Task::none();
        }
        self.push_nav(Route::Tab(Tab::Messages));
        if let Some(conv) = self.conversations.iter().find(|c| c.users.iter().any(|u| u.id == user_id)) {
            let id = conv.id.clone();
            return self.select_conversation(id);
        }
        let my_id = self.state.me.as_ref().map(|m| m.id).unwrap_or(0);
        let my_name = self.state.me.as_ref().map(|m| m.username.clone()).unwrap_or_default();
        let placeholder_id = format!("user:{user_id}");

        let (peer_name, peer_avatar) = if let Some(p) = self.profile.as_ref().filter(|p| p.id == user_id) {
            (p.username.clone(), p.avatar_url.clone())
        } else if let Some(t) = self.current_playing_track.as_ref().and_then(|t| t.user.as_ref()).filter(|u| u.id == user_id) {
            (t.username.clone(), t.avatar_url.clone())
        } else {
            (format!("User {user_id}"), None)
        };

        let user = ConversationUser {
            id: user_id,
            urn: format!("soundcloud:users:{user_id}"),
            username: peer_name,
            avatar_url: peer_avatar,
        };
        let my_user = ConversationUser {
            id: my_id,
            urn: format!("soundcloud:users:{my_id}"),
            username: my_name,
            avatar_url: self.state.me.as_ref().and_then(|m| m.avatar_url.clone()),
        };
        self.conversations.insert(0, ConversationItem {
            id: placeholder_id.clone(),
            last_message: None,
            unread: false,
            users: vec![my_user, user],
        });
        self.select_conversation(placeholder_id)
    }

    pub(super) fn view_messages(&self) -> Element<'_, Message> {
        if !self.state.authenticated {
            let sign_in_btn = button(
                row![
                    text(icons::USER).font(FA_SOLID).size(14),
                    text("Sign in to SoundCloud").size(14).font(UI_BOLD),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .on_press(Message::LoginStart)
            .padding(Padding::from([10, 20]))
            .style(|_, status| design_system::primary_btn_style(status));

            return container(
                column![
                    text(icons::ENVELOPE)
                        .font(FA_SOLID)
                        .size(54)
                        .style(|_| t_color(design_system::ACCENT_ORANGE)),
                    text("Direct Messages")
                        .size(22)
                        .font(UI_BOLD)
                        .style(|_| t_color(design_system::TEXT_PRIMARY)),
                    text("Sign in to your SoundCloud account to view and send direct messages.")
                        .size(13)
                        .style(|_| t_color(design_system::TEXT_SECONDARY)),
                    Space::new(Length::Fixed(0.0), Length::Fixed(12.0)),
                    sign_in_btn,
                ]
                .spacing(10)
                .align_x(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
        }

        let my_id = self.state.me.as_ref().map(|m| m.id).unwrap_or(0);

        // --- Left Pane: Conversation List ---
        let list_header = row![
            text("Messages")
                .size(18)
                .font(UI_BOLD)
                .style(|_| t_color(design_system::TEXT_PRIMARY)),
            horizontal_space(),
            button(
                container(
                    text(icons::CLOCK_ROTATE_LEFT)
                        .font(FA_SOLID)
                        .size(14)
                        .style(|_| t_color(design_system::TEXT_SECONDARY)),
                )
                .center_x(Length::Fixed(28.0))
                .center_y(Length::Fixed(28.0)),
            )
            .on_press(Message::RefreshMessages)
            .padding(0)
            .style(|_, status| design_system::circle_ctrl_btn_style(false, false, status)),
        ]
        .padding(Padding::from([12, 16]))
        .align_y(iced::Alignment::Center);

        let conv_content: Element<'_, Message> = if self.conversations_loading && self.conversations.is_empty() {
            container(self.loading_view())
                .width(Length::Fill)
                .height(Length::Fixed(200.0))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        } else if let Some(err) = &self.conversations_error {
            container(
                column![
                    text(icons::XMARK)
                        .font(FA_SOLID)
                        .size(24)
                        .style(|_| t_color(DANGER_RED)),
                    text("Failed to load messages")
                        .size(13)
                        .font(UI_BOLD)
                        .style(|_| t_color(design_system::TEXT_PRIMARY)),
                    text(err.clone())
                        .size(11)
                        .style(|_| t_color(design_system::TEXT_MUTED)),
                    button(text("Retry").size(12))
                        .on_press(Message::RefreshMessages)
                        .padding(Padding::from([4, 12]))
                        .style(|_, status| design_system::primary_btn_style(status)),
                ]
                .spacing(8)
                .align_x(iced::Alignment::Center),
            )
            .padding(20)
            .center_x(Length::Fill)
            .into()
        } else if self.conversations.is_empty() {
            container(
                column![
                    text(icons::COMMENTS)
                        .font(FA_SOLID)
                        .size(32)
                        .style(|_| t_color(design_system::TEXT_MUTED)),
                    text("No conversations yet")
                        .size(14)
                        .font(UI_BOLD)
                        .style(|_| t_color(design_system::TEXT_PRIMARY)),
                    text("Visit any artist's profile and click the Message button to start chatting.")
                        .size(12)
                        .style(|_| t_color(design_system::TEXT_SECONDARY)),
                ]
                .spacing(8)
                .padding(Padding::from([20, 16]))
                .align_x(iced::Alignment::Center),
            )
            .padding(24)
            .center_x(Length::Fill)
            .into()
        } else {
            let mut list_col = column![].spacing(2).padding(pad4(0.0, 6.0, 10.0, 6.0));
            for conv in &self.conversations {
                let is_selected = self.selected_conversation_id.as_deref() == Some(&conv.id);
                let peer = conv.peer_user(my_id);
                let peer_name = peer.map(|u| clean_username(&u.username).to_string()).unwrap_or_else(|| "SoundCloud User".to_string());
                let peer_avatar = peer.and_then(|u| u.avatar_url.as_deref());
                let peer_id = peer.map(|u| u.id).unwrap_or(0);

                let avatar_tile = self.artwork_tile(peer_avatar, peer_id, &peer_name, 40.0, true);

                let last_text = conv
                    .last_message
                    .as_ref()
                    .map(|m| m.content.replace('\n', " "))
                    .unwrap_or_else(|| "No messages yet".to_string());
                let truncated_last = trunc(&last_text, 36);

                let unread_dot: Element<'_, Message> = if conv.unread {
                    container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0)))
                        .style(|_| container::Style {
                            background: Some(Background::Color(design_system::ACCENT_ORANGE)),
                            border: Border {
                                radius: border::Radius::from(4.0),
                                width: 0.0,
                                color: Color::TRANSPARENT,
                            },
                            ..container::Style::default()
                        })
                        .into()
                } else {
                    Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into()
                };

                let user_col = column![
                    row![
                        text(peer_name)
                            .size(13)
                            .font(if conv.unread || is_selected { UI_BOLD } else { iced::Font::DEFAULT })
                            .style(move |_| t_color(if is_selected {
                                design_system::TEXT_PRIMARY
                            } else {
                                design_system::TEXT_SECONDARY
                            })),
                        horizontal_space(),
                        unread_dot,
                    ]
                    .align_y(iced::Alignment::Center),
                    text(truncated_last)
                        .size(11)
                        .style(move |_| t_color(if conv.unread {
                            design_system::TEXT_PRIMARY
                        } else {
                            design_system::TEXT_MUTED
                        })),
                ]
                .spacing(3)
                .width(Length::Fill);

                let row_btn = button(
                    row![avatar_tile, user_col]
                        .spacing(10)
                        .padding(Padding::from([6, 8]))
                        .align_y(iced::Alignment::Center),
                )
                .on_press(Message::SelectConversation(conv.id.clone()))
                .width(Length::Fill)
                .padding(0)
                .style(move |_, status| button::Style {
                    background: match status {
                        button::Status::Hovered => Some(Background::Color(design_system::GLASS_HOVER)),
                        button::Status::Pressed => Some(Background::Color(design_system::GLASS_ACTIVE)),
                        _ => {
                            if is_selected {
                                Some(Background::Color(Color::from_rgba(1.0, 0.333, 0.0, 0.12)))
                            } else {
                                None
                            }
                        }
                    },
                    border: Border {
                        radius: border::Radius::from(design_system::RADIUS_MD),
                        width: if is_selected { 1.0 } else { 0.0 },
                        color: if is_selected {
                            Color::from_rgba(1.0, 0.333, 0.0, 0.35)
                        } else {
                            Color::TRANSPARENT
                        },
                    },
                    shadow: Shadow::default(),
                    ..button::Style::default()
                });

                list_col = list_col.push(row_btn);
            }
            self.v_scrollable(list_col).into()
        };

        let left_pane = container(column![list_header, conv_content].spacing(4))
            .width(Length::Fixed(280.0))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BG_MUTED)),
                border: Border {
                    radius: border::Radius::from(design_system::RADIUS_MD),
                    width: 1.0,
                    color: design_system::BORDER_SUBTLE,
                },
                ..container::Style::default()
            });

        // --- Right Pane: Chat Stream & Composer ---
        let right_pane: Element<'_, Message> = match &self.selected_conversation_id {
            None => container(
                column![
                    text(icons::ENVELOPE)
                        .font(FA_SOLID)
                        .size(40)
                        .style(|_| t_color(design_system::TEXT_MUTED)),
                    text("Select a conversation")
                        .size(16)
                        .font(UI_BOLD)
                        .style(|_| t_color(design_system::TEXT_SECONDARY)),
                    text("Choose a conversation from the left to start chatting.")
                        .size(12)
                        .style(|_| t_color(design_system::TEXT_MUTED)),
                ]
                .spacing(10)
                .align_x(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BG_MUTED)),
                border: Border {
                    radius: border::Radius::from(design_system::RADIUS_MD),
                    width: 1.0,
                    color: design_system::BORDER_SUBTLE,
                },
                ..container::Style::default()
            })
            .into(),
            Some(conv_id) => {
                let current_conv = self.conversations.iter().find(|c| &c.id == conv_id);
                let peer = current_conv.and_then(|c| c.peer_user(my_id));
                let peer_name = peer.map(|u| clean_username(&u.username).to_string()).unwrap_or_else(|| "SoundCloud User".to_string());
                let peer_avatar = peer.and_then(|u| u.avatar_url.as_deref());
                let peer_id = peer.map(|u| u.id).unwrap_or(0);

                let profile_btn: Element<'_, Message> = if peer_id > 0 {
                    button(
                        row![
                            text(icons::USER).font(FA_SOLID).size(12),
                            text("View Profile").size(12).font(UI_BOLD),
                        ]
                        .spacing(6)
                        .align_y(iced::Alignment::Center),
                    )
                    .on_press(Message::OpenProfile(peer_id))
                    .padding(Padding::from([5, 12]))
                    .style(|_, status| design_system::icon_btn_style(false, None, status))
                    .into()
                } else {
                    Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into()
                };

                let chat_header = row![
                    self.artwork_tile(peer_avatar, peer_id, &peer_name, 36.0, true),
                    column![
                        text(peer_name.clone())
                            .size(14)
                            .font(UI_BOLD)
                            .style(|_| t_color(design_system::TEXT_PRIMARY)),
                        text("Active on SoundCloud")
                            .size(11)
                            .style(|_| t_color(design_system::TEXT_MUTED)),
                    ]
                    .spacing(1),
                    horizontal_space(),
                    profile_btn,
                ]
                .padding(Padding::from([10, 16]))
                .align_y(iced::Alignment::Center);

                let messages_stream: Element<'_, Message> = if self.active_messages_loading && self.active_messages.is_empty() {
                    container(self.loading_view())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill)
                        .into()
                } else if let Some(err) = &self.active_messages_error {
                    container(
                        column![
                            text(format!("Failed to load messages: {err}"))
                                .size(12)
                                .style(|_| t_color(design_system::TEXT_MUTED)),
                            button(text("Retry").size(12))
                                .on_press(Message::SelectConversation(conv_id.clone()))
                                .padding(Padding::from([4, 12]))
                                .style(|_, status| design_system::primary_btn_style(status)),
                        ]
                        .spacing(8)
                        .align_x(iced::Alignment::Center),
                    )
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
                } else if self.active_messages.is_empty() {
                    container(
                        column![
                            text("No messages yet")
                                .size(14)
                                .font(UI_BOLD)
                                .style(|_| t_color(design_system::TEXT_SECONDARY)),
                            text("Send a message below to start the conversation.")
                                .size(12)
                                .style(|_| t_color(design_system::TEXT_MUTED)),
                        ]
                        .spacing(6)
                        .align_x(iced::Alignment::Center),
                    )
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
                } else {
                    let mut chat_col = column![].spacing(10).padding(Padding::from([12, 16]));
                    for msg in &self.active_messages {
                        let is_mine = msg
                            .sender
                            .as_ref()
                            .map(|s| s.id == my_id || (my_id > 0 && s.urn.ends_with(&format!(":{my_id}"))))
                            .unwrap_or(false);

                        let time_str = format_message_timestamp(msg.sent_at.as_deref());

                        let bubble_content = column![
                            text(msg.content.clone())
                                .size(13)
                                .style(|_| t_color(design_system::TEXT_PRIMARY)),
                            if !time_str.is_empty() {
                                text(time_str)
                                    .size(9)
                                    .style(|_| t_color(design_system::TEXT_MUTED))
                            } else {
                                text("").size(0)
                            },
                        ]
                        .spacing(2);

                        let bubble = container(bubble_content)
                            .padding(Padding::from([8, 12]))
                            .max_width(460.0)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(if is_mine {
                                    Color::from_rgba(1.0, 0.333, 0.0, 0.20)
                                } else {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.07)
                                })),
                                border: Border {
                                    radius: if is_mine {
                                        border::Radius {
                                            top_left: 12.0,
                                            top_right: 12.0,
                                            bottom_right: 2.0,
                                            bottom_left: 12.0,
                                        }
                                    } else {
                                        border::Radius {
                                            top_left: 12.0,
                                            top_right: 12.0,
                                            bottom_right: 12.0,
                                            bottom_left: 2.0,
                                        }
                                    },
                                    width: 1.0,
                                    color: if is_mine {
                                        Color::from_rgba(1.0, 0.333, 0.0, 0.35)
                                    } else {
                                        design_system::BORDER_SUBTLE
                                    },
                                },
                                ..container::Style::default()
                            });

                        let msg_row: Element<'_, Message> = if is_mine {
                            row![horizontal_space(), bubble]
                                .width(Length::Fill)
                                .into()
                        } else {
                            row![bubble, horizontal_space()]
                                .width(Length::Fill)
                                .into()
                        };

                        chat_col = chat_col.push(msg_row);
                    }
                    self.v_scrollable(chat_col).height(Length::Fill).into()
                };

                let can_send = !self.message_input.trim().is_empty() && !self.sending_message;

                let send_btn = button(
                    container(
                        text(icons::PAPER_PLANE)
                            .font(FA_SOLID)
                            .size(13)
                            .style(move |_| t_color(if can_send {
                                Color::WHITE
                            } else {
                                design_system::TEXT_MUTED
                            })),
                    )
                    .center_x(Length::Fixed(32.0))
                    .center_y(Length::Fixed(32.0)),
                )
                .padding(0)
                .style(move |_, status| {
                    if can_send {
                        design_system::primary_btn_style(status)
                    } else {
                        button::Style {
                            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                            border: Border {
                                radius: border::Radius::from(design_system::RADIUS_PILL),
                                width: 0.0,
                                color: Color::TRANSPARENT,
                            },
                            ..button::Style::default()
                        }
                    }
                });

                let send_btn: Element<'_, Message> = if can_send {
                    send_btn.on_press(Message::SendMessageSubmit).into()
                } else {
                    send_btn.into()
                };

                let composer = row![
                    text_input("Write a message…", &self.message_input)
                        .on_input(Message::MessageInputChanged)
                        .on_submit(Message::SendMessageSubmit)
                        .padding(Padding::from([8, 14]))
                        .size(13)
                        .width(Length::Fill)
                        .style(|_, status| text_input::Style {
                            background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.05)),
                            border: Border {
                                radius: border::Radius::from(design_system::RADIUS_PILL),
                                width: 1.0,
                                color: match status {
                                    text_input::Status::Focused => design_system::BORDER_FOCUS,
                                    text_input::Status::Hovered => design_system::BORDER_HOVER,
                                    _ => design_system::BORDER_SUBTLE,
                                },
                            },
                            icon: Color::TRANSPARENT,
                            placeholder: design_system::TEXT_MUTED,
                            value: design_system::TEXT_PRIMARY,
                            selection: design_system::ACCENT_ORANGE,
                        }),
                    send_btn,
                ]
                .spacing(8)
                .padding(Padding::from([10, 16]))
                .align_y(iced::Alignment::Center);

                container(
                    column![
                        chat_header,
                        container(Space::new(Length::Fill, Length::Fixed(1.0)))
                            .style(|_| container::Style {
                                background: Some(Background::Color(design_system::BORDER_SUBTLE)),
                                ..container::Style::default()
                            }),
                        container(messages_stream).height(Length::Fill),
                        container(Space::new(Length::Fill, Length::Fixed(1.0)))
                            .style(|_| container::Style {
                                background: Some(Background::Color(design_system::BORDER_SUBTLE)),
                                ..container::Style::default()
                            }),
                        composer,
                    ]
                    .spacing(0),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BG_MUTED)),
                    border: Border {
                        radius: border::Radius::from(design_system::RADIUS_MD),
                        width: 1.0,
                        color: design_system::BORDER_SUBTLE,
                    },
                    ..container::Style::default()
                })
                .into()
            }
        };

        row![left_pane, right_pane]
            .spacing(12)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ConversationItem, ConversationLastMessage, ConversationUser, DirectMessageItem};

    #[test]
    fn test_format_message_timestamp_cases() {
        assert_eq!(format_message_timestamp(None), "");
        assert_eq!(
            format_message_timestamp(Some("2026-11-21T14:35:00Z")),
            "14:35"
        );
        assert_eq!(
            format_message_timestamp(Some("2026-11-21T09:05:22.123Z")),
            "09:05"
        );
        assert_eq!(format_message_timestamp(Some("Just now")), "Just now");
        assert_eq!(format_message_timestamp(Some("12:00")), "12:00");
    }

    #[test]
    fn test_peer_user_resolution() {
        let me = ConversationUser {
            id: 100,
            urn: "soundcloud:users:100".into(),
            username: "me".into(),
            avatar_url: None,
        };
        let artist = ConversationUser {
            id: 200,
            urn: "soundcloud:users:200".into(),
            username: "CoolArtist".into(),
            avatar_url: Some("https://example.com/avatar.jpg".into()),
        };

        let conv = ConversationItem {
            id: "conv_123".into(),
            last_message: None,
            unread: false,
            users: vec![me.clone(), artist.clone()],
        };

        // Looking up peer for my_id=100 returns CoolArtist
        let peer = conv.peer_user(100).expect("peer found");
        assert_eq!(peer.id, 200);
        assert_eq!(peer.username, "CoolArtist");

        // Looking up peer for my_id=200 returns me
        let peer_of_artist = conv.peer_user(200).expect("peer found");
        assert_eq!(peer_of_artist.id, 100);
        assert_eq!(peer_of_artist.username, "me");

        // Self-chat (only one participant)
        let self_conv = ConversationItem {
            id: "conv_self".into(),
            last_message: None,
            unread: false,
            users: vec![me.clone()],
        };
        let peer_self = self_conv.peer_user(100).expect("peer found");
        assert_eq!(peer_self.id, 100);
    }

    #[test]
    fn test_message_chronological_sorting() {
        let mut msgs = [
            DirectMessageItem {
                urn: "m3".into(),
                content: "Third".into(),
                sender: None,
                sent_at: Some("2026-11-21T15:00:00Z".into()),
            },
            DirectMessageItem {
                urn: "m1".into(),
                content: "First".into(),
                sender: None,
                sent_at: Some("2026-11-21T13:00:00Z".into()),
            },
            DirectMessageItem {
                urn: "m4".into(),
                content: "Undated".into(),
                sender: None,
                sent_at: None,
            },
            DirectMessageItem {
                urn: "m2".into(),
                content: "Second".into(),
                sender: None,
                sent_at: Some("2026-11-21T14:00:00Z".into()),
            },
        ];

        msgs.sort_by(|a, b| match (&a.sent_at, &b.sent_at) {
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });

        assert_eq!(msgs[0].content, "First");
        assert_eq!(msgs[1].content, "Second");
        assert_eq!(msgs[2].content, "Third");
        assert_eq!(msgs[3].content, "Undated");
    }

    #[test]
    fn test_unread_count_calculation() {
        let convs = [
            ConversationItem {
                id: "c1".into(),
                last_message: None,
                unread: true,
                users: vec![],
            },
            ConversationItem {
                id: "c2".into(),
                last_message: None,
                unread: false,
                users: vec![],
            },
            ConversationItem {
                id: "c3".into(),
                last_message: None,
                unread: true,
                users: vec![],
            },
        ];

        let unread_count = convs.iter().filter(|c| c.unread).count();
        assert_eq!(unread_count, 2);
    }

    #[test]
    fn test_conversation_last_message_preview() {
        let msg = ConversationLastMessage {
            content: "Hello\nWorld\nFrom SoundCloud".into(),
            sender_urn: Some("soundcloud:users:42".into()),
            sent_at: Some("2026-11-21T12:00:00Z".into()),
        };

        let flattened = msg.content.replace('\n', " ");
        assert_eq!(flattened, "Hello World From SoundCloud");
        let preview = trunc(&flattened, 15);
        assert!(preview.len() <= 18); // includes ellipsis if truncated
    }

    #[test]
    fn test_can_send_message_preflight_rejection() {
        let check = crate::api::CanSendMessageResponse {
            is_send_allowed: false,
            reason: Some("Recipient allows messages only from followed users.".into()),
        };
        assert!(!check.is_send_allowed);
        let error_msg = check.reason.unwrap_or_else(|| "default error".into());
        assert_eq!(error_msg, "Recipient allows messages only from followed users.");
    }
}
