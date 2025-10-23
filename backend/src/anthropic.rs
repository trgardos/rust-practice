use serde::{Deserialize, Serialize};
use std::env;

const ANTHROPIC_API_URL: &str = "https://api.anthropic.com/v1/messages";
const DEFAULT_MODEL: &str = "claude-haiku-4-5-20251001";
const API_VERSION: &str = "2023-06-01";

#[derive(Debug, Clone)]
pub struct AnthropicClient {
    api_key: String,
    http_client: reqwest::Client,
}

#[derive(Debug, Serialize)]
struct MessageRequest {
    model: String,
    max_tokens: u32,
    messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
struct MessageResponse {
    #[allow(dead_code)]
    id: String,
    #[allow(dead_code)]
    r#type: String,
    #[allow(dead_code)]
    role: String,
    content: Vec<ContentBlock>,
    #[allow(dead_code)]
    model: String,
    #[allow(dead_code)]
    stop_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ContentBlock {
    #[allow(dead_code)]
    r#type: String,
    text: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GeneratedAssignment {
    pub title: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
    pub starter_code: Option<String>,
    pub solution_template: Option<String>,
    pub test_cases: Option<String>,
    pub hints: Option<String>,
}

impl AnthropicClient {
    pub fn new() -> Result<Self, String> {
        let api_key = env::var("ANTHROPIC_API_KEY")
            .map_err(|_| "ANTHROPIC_API_KEY not found in environment".to_string())?;

        if api_key.is_empty() || api_key == "your_api_key_here" {
            return Err("ANTHROPIC_API_KEY is not properly configured".to_string());
        }

        let http_client = reqwest::Client::new();

        Ok(Self {
            api_key,
            http_client,
        })
    }

    pub async fn generate_assignment(
        &self,
        chapter: i64,
        difficulty: &str,
        topic: &str,
    ) -> Result<GeneratedAssignment, String> {
        let system_prompt = self.build_system_prompt();
        let user_prompt = self.build_user_prompt(chapter, difficulty, topic);

        let response_text = self
            .call_api(&system_prompt, &user_prompt)
            .await
            .map_err(|e| format!("API call failed: {}", e))?;

        self.parse_assignment_response(&response_text, chapter, difficulty)
    }

    fn build_system_prompt(&self) -> String {
        r#"You are an expert Rust programming instructor creating educational coding assignments for undergraduate data science students learning Rust.

Your task is to generate short, focused Rust coding challenges (10-20 lines of code) that teach specific concepts from The Rust Programming Language Book.

IMPORTANT: Return your response as a valid JSON object with this exact structure:
{
  "title": "Assignment title",
  "description": "Clear instructions for the student (what to implement, expected behavior, example input/output)",
  "starter_code": "fn main() {\n    // TODO: implement solution\n}",
  "solution_template": "Expected function signature or structure (optional)",
  "test_cases": "Example test cases or expected outputs",
  "hints": "Helpful hints for students (optional)"
}

Guidelines:
- Keep code challenges to 10-20 lines
- Provide clear, specific instructions
- Include starter code when appropriate
- Suggest test cases or example inputs/outputs
- Make difficulty appropriate for the chapter
- Focus on one or two key concepts per assignment"#.to_string()
    }

    fn build_user_prompt(&self, chapter: i64, difficulty: &str, topic: &str) -> String {
        format!(
            r#"Generate a Rust coding assignment with these requirements:

Chapter: {} (The Rust Programming Language Book)
Difficulty: {}
Topic/Concept: {}

Create an assignment that:
1. Teaches the specified topic/concept from chapter {}
2. Is appropriate for {} difficulty level
3. Requires 10-20 lines of code to solve
4. Includes clear instructions and example input/output
5. Provides starter code to help students get started

Return the assignment as a JSON object following the format in the system prompt."#,
            chapter, difficulty, topic, chapter, difficulty
        )
    }

    async fn call_api(&self, system: &str, user_message: &str) -> Result<String, String> {
        let request = MessageRequest {
            model: DEFAULT_MODEL.to_string(),
            max_tokens: 4096,
            system: Some(system.to_string()),
            messages: vec![Message {
                role: "user".to_string(),
                content: user_message.to_string(),
            }],
        };

        tracing::info!(
            "Calling Anthropic API with model: {}",
            request.model
        );

        let response = self
            .http_client
            .post(ANTHROPIC_API_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(format!("API returned error {}: {}", status, error_text));
        }

        let message_response: MessageResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse response: {}", e))?;

        // Extract text from first content block
        let text = message_response
            .content
            .first()
            .ok_or("No content in response")?
            .text
            .clone();

        tracing::info!("Received response from Anthropic API ({} chars)", text.len());

        Ok(text)
    }

    fn parse_assignment_response(
        &self,
        response_text: &str,
        chapter: i64,
        difficulty: &str,
    ) -> Result<GeneratedAssignment, String> {
        // Try to extract JSON from markdown code blocks if present
        let json_text = if response_text.contains("```json") {
            response_text
                .split("```json")
                .nth(1)
                .and_then(|s| s.split("```").next())
                .map(|s| s.trim())
                .ok_or("Failed to extract JSON from markdown code block")?
        } else if response_text.contains("```") {
            response_text
                .split("```")
                .nth(1)
                .and_then(|s| s.split("```").next())
                .map(|s| s.trim())
                .ok_or("Failed to extract JSON from code block")?
        } else {
            response_text.trim()
        };

        let mut assignment: GeneratedAssignment = serde_json::from_str(json_text)
            .map_err(|e| format!("Failed to parse JSON response: {}. Response: {}", e, json_text))?;

        // Ensure chapter and difficulty match request (override AI response if present)
        assignment.chapter = Some(chapter);
        assignment.difficulty = Some(difficulty.to_string());

        Ok(assignment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_json_response() {
        let client = AnthropicClient {
            api_key: "test".to_string(),
            http_client: reqwest::Client::new(),
        };

        let json = r#"{
  "title": "Test Assignment",
  "description": "Write a function",
  "starter_code": "fn main() {}",
  "solution_template": null,
  "test_cases": "assert_eq!(add(2, 2), 4);",
  "hints": "Use the + operator"
}"#;

        let result = client.parse_assignment_response(json, 3, "beginner");
        assert!(result.is_ok());
        let assignment = result.unwrap();
        assert_eq!(assignment.title, "Test Assignment");
        assert_eq!(assignment.chapter, Some(3));
        assert_eq!(assignment.difficulty, Some("beginner".to_string()));
    }
}
