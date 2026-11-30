use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::{self, AppState};
use crate::error::{AppError, AppResult};
use crate::storage::settings::Settings;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub settings: Settings,
    /// One-time messages about repaired/migrated settings.
    pub notices: Vec<String>,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>, take_notices: Option<bool>) -> SettingsPayload {
    let notices = if take_notices.unwrap_or(false) {
        std::mem::take(&mut *state.notices.lock().unwrap_or_else(|e| e.into_inner()))
    } else {
        Vec::new()
    };
    SettingsPayload { settings: state.settings(), notices }
}

#[tauri::command]
pub fn update_settings(app: AppHandle, patch: serde_json::Value) -> AppResult<Settings> {
    if serde_json::to_string(&patch).map(|s| s.len()).unwrap_or(usize::MAX) > 64 * 1024 {
        return Err(AppError::Invalid("Settings update is too large.".into()));
    }
    app_state::update_settings(&app, &patch)
}

/// Restores defaults. `section` limits the reset to one section.
#[tauri::command]
pub fn reset_settings(app: AppHandle, state: State<'_, AppState>, section: Option<String>) -> AppResult<Settings> {
    let mut next = state.settings();
    let defaults = Settings::default();
    match section.as_deref() {
        None => next = defaults,
        Some("general") => next.general = defaults.general,
        Some("spotlight") => next.spotlight = defaults.spotlight,
        Some("shortcuts") => next.shortcuts = defaults.shortcuts,
        Some("capsLock") => next.caps_lock = defaults.caps_lock,
        Some("appearance") => next.appearance = defaults.appearance,
        Some(other) => return Err(AppError::Invalid(format!("Unknown settings section \"{other}\"."))),
    }
    app_state::replace_settings(&app, next)
}

/// AI request payload sent from the frontend.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AIRequestPayload {
    pub provider: String,
    pub model: Option<String>,
    pub system_prompt: Option<String>,
    pub user_message: String,
}

/// AI response returned to the frontend.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AIResponse {
    pub content: String,
    pub role: String,
    pub model: String,
    pub usage: Option<serde_json::Value>,
}

/// Send an AI request to the configured provider using BYOK credentials.
#[tauri::command]
pub async fn send_ai_request(state: State<'_, AppState>, request: AIRequestPayload) -> AppResult<AIResponse> {
    let settings = state.settings();

    // Get AI settings
    let ai_settings = &settings.ai;

    // Use provider from request or fall back to settings
    let provider = if request.provider.is_empty() {
        &ai_settings.provider
    } else {
        &request.provider
    };

    if provider.is_empty() {
        return Err(AppError::Invalid("No AI provider selected. Please configure AI settings first.".into()));
    }

    // Get API key from settings (stored encrypted/locally)
    let api_key = &ai_settings.api_key;
    if api_key.is_empty() {
        return Err(AppError::Invalid("No API key configured. Please add an API key in AI settings.".into()));
    }

    // Get model from request or settings
    let model = request.model.clone().unwrap_or_else(|| ai_settings.model.clone());

    // Build the system prompt
    let system_prompt = request.system_prompt.unwrap_or_else(|| "You are a helpful assistant.".into());

    // Call the appropriate provider API
    let response = match provider.as_str() {
        "openai" => call_openai(api_key, &model, &system_prompt, &request.user_message).await,
        "anthropic" => call_anthropic(api_key, &model, &system_prompt, &request.user_message).await,
        "google" => call_google(api_key, &model, &system_prompt, &request.user_message).await,
        "custom" => Err(AppError::Invalid("Custom OpenAI-compatible provider not yet implemented.".into())),
        _ => Err(AppError::Invalid(format!("Unsupported AI provider: {}", provider))),
    }?;

    Ok(AIResponse {
        content: response.content,
        role: response.role,
        model: response.model,
        usage: response.usage,
    })
}

struct AIProviderResponse {
    content: String,
    role: String,
    model: String,
    usage: Option<serde_json::Value>,
}

async fn call_openai(
    api_key: &str,
    model: &str,
    system_prompt: &str,
    user_message: &str,
) -> AppResult<AIProviderResponse> {
    use reqwest::Client;
    use serde_json::json;

    let client = Client::new();
    let model_to_use = if model.is_empty() { "gpt-4o" } else { model };

    let payload = json!({
        "model": model_to_use,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_message }
        ],
        "temperature": 0.7,
    });

    let response = client
        .post("https://api.openai.com/v1/chat/completions")
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("OpenAI request failed: {}", e)))?;

    let status = response.status();
    let response_text = response.text().await
        .map_err(|e| AppError::Platform(format!("Failed to read OpenAI response: {}", e)))?;

    if !status.is_success() {
        let error: serde_json::Value = serde_json::from_str(&response_text).unwrap_or_else(|_| json!({ "error": { "message": response_text } }));
        let msg = error["error"]["message"].as_str().unwrap_or("Unknown error");
        return Err(AppError::Platform(format!("OpenAI API error: {}", msg)));
    }

    let data: serde_json::Value = serde_json::from_str(&response_text)
        .map_err(|e| AppError::Platform(format!("Failed to parse OpenAI response: {}", e)))?;

    let content = data["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("No response generated")
        .to_string();

    let role = data["choices"][0]["message"]["role"]
        .as_str()
        .unwrap_or("assistant")
        .to_string();

    let model_used = data["model"].as_str().unwrap_or(model_to_use).to_string();

    let usage = data["usage"].clone();

    Ok(AIProviderResponse { content, role, model: model_used, usage: Some(usage) })
}

async fn call_anthropic(
    api_key: &str,
    model: &str,
    system_prompt: &str,
    user_message: &str,
) -> AppResult<AIProviderResponse> {
    use reqwest::Client;
    use serde_json::json;

    let client = Client::new();
    let model_to_use = if model.is_empty() { "claude-3-5-sonnet-20241022" } else { model };

    let payload = json!({
        "model": model_to_use,
        "max_tokens": 1000,
        "system": system_prompt,
        "messages": [
            { "role": "user", "content": user_message }
        ],
    });

    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Anthropic request failed: {}", e)))?;

    let status = response.status();
    let response_text = response.text().await
        .map_err(|e| AppError::Platform(format!("Failed to read Anthropic response: {}", e)))?;

    if !status.is_success() {
        let error: serde_json::Value = serde_json::from_str(&response_text).unwrap_or_else(|_| json!({ "error": { "message": response_text } }));
        let msg = error["error"]["message"].as_str().unwrap_or("Unknown error");
        return Err(AppError::Platform(format!("Anthropic API error: {}", msg)));
    }

    let data: serde_json::Value = serde_json::from_str(&response_text)
        .map_err(|e| AppError::Platform(format!("Failed to parse Anthropic response: {}", e)))?;

    let text_content = data["content"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|block| {
                    if block["type"] == "text" {
                        block["text"].as_str()
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_else(|| "No response generated".to_string());

    let model_used = data["model"].as_str().unwrap_or(model_to_use).to_string();

    Ok(AIProviderResponse {
        content: text_content,
        role: "assistant".to_string(),
        model: model_used,
        usage: Some(json!({ "input_tokens": data["usage"]["input_tokens"], "output_tokens": data["usage"]["output_tokens"] })),
    })
}

async fn call_google(
    api_key: &str,
    model: &str,
    system_prompt: &str,
    user_message: &str,
) -> AppResult<AIProviderResponse> {
    use reqwest::Client;
    use serde_json::json;

    let client = Client::new();
    let model_to_use = if model.is_empty() { "gemini-1.5-flash" } else { model };

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model_to_use, api_key
    );

    let contents = vec![
        json!({
            "parts": [{ "text": user_message }]
        })
    ];

    // Only add system instruction if provided
    let payload = if !system_prompt.is_empty() && system_prompt != "You are a helpful assistant." {
        json!({
            "contents": contents,
            "systemInstruction": {
                "text": system_prompt
            }
        })
    } else {
        json!({
            "contents": contents
        })
    };

    let response = client
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Google Gemini request failed: {}", e)))?;

    let status = response.status();
    let response_text = response.text().await
        .map_err(|e| AppError::Platform(format!("Failed to read Google response: {}", e)))?;

    if !status.is_success() {
        let error: serde_json::Value = serde_json::from_str(&response_text).unwrap_or_else(|_| json!({ "error": { "message": response_text } }));
        let msg = error["error"]["message"].as_str().unwrap_or("Unknown error");
        return Err(AppError::Platform(format!("Google Gemini API error: {}", msg)));
    }

    let data: serde_json::Value = serde_json::from_str(&response_text)
        .map_err(|e| AppError::Platform(format!("Failed to parse Google response: {}", e)))?;

    let empty_vec = Vec::new();
    let candidates = data["candidates"].as_array().unwrap_or(&empty_vec);
    let content = candidates
        .first()
        .and_then(|c| c["content"].as_object())
        .and_then(|c| c["parts"].as_array())
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_else(|| "No response generated".to_string());

    let model_used = data["modelVersion"].as_str().unwrap_or(model_to_use).to_string();

    Ok(AIProviderResponse {
        content,
        role: "assistant".to_string(),
        model: model_used,
        usage: Some(json!({ "promptTokenCount": data["usageMetadata"]["promptTokenCount"], "candidatesTokenCount": data["usageMetadata"]["candidatesTokenCount"] })),
    })
}
