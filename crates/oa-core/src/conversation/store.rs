//! 对话存储。
//!
//! ConversationStore 管理所有活跃对话的内存缓存
//! 和 JSON 文件持久化。支持按 ID 增删改查。

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tracing::debug;
use uuid::Uuid;

use super::message::{Conversation, ConversationSummary, Message};

/// 原子写入文件：先写临时文件，再 rename。避免崩溃时文件损坏。
fn atomic_write(path: &Path, json: &str) -> Result<(), io::Error> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// 对话存储管理
pub struct ConversationStore {
    /// 内存缓存：所有已加载的对话
    conversations: HashMap<Uuid, Conversation>,
    /// 数据目录（对话 JSON 文件存储位置）
    data_dir: PathBuf,
    /// 索引文件路径
    index_path: PathBuf,
}

impl ConversationStore {
    /// 创建新的对话存储
    pub fn new(data_dir: PathBuf) -> Self {
        let index_path = data_dir.join("index.json");
        Self {
            conversations: HashMap::new(),
            data_dir,
            index_path,
        }
    }

    /// 从磁盘加载所有对话索引
    pub fn load_index(&self) -> Result<Vec<ConversationSummary>, StoreError> {
        if !self.index_path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&self.index_path).map_err(|e| StoreError::Read {
            path: self.index_path.clone(),
            source: e,
        })?;

        let summaries: Vec<ConversationSummary> =
            serde_json::from_str(&content).map_err(|e| StoreError::Deserialize {
                path: self.index_path.clone(),
                source: e,
            })?;

        Ok(summaries)
    }

    /// 启动时从磁盘恢复所有对话
    pub fn load_all(&mut self) -> Result<(), StoreError> {
        let summaries = self.load_index()?;
        for s in summaries {
            // 跳过已在内存中的
            if self.conversations.contains_key(&s.id) {
                continue;
            }
            self.load_conversation(s.id).ok();
        }
        Ok(())
    }

    /// 保存索引到磁盘
    fn save_index(&self) -> Result<(), StoreError> {
        let summaries: Vec<ConversationSummary> = self
            .conversations
            .values()
            .map(|c| c.to_summary())
            .collect();

        // 创建数据目录（如果不存在）
        fs::create_dir_all(&self.data_dir).map_err(|e| StoreError::Write {
            path: self.data_dir.clone(),
            source: e,
        })?;

        let json = serde_json::to_string_pretty(&summaries)
            .map_err(|e| StoreError::Serialize { source: e })?;

        atomic_write(&self.index_path, &json).map_err(|e| StoreError::Write {
            path: self.index_path.clone(),
            source: e,
        })?;

        Ok(())
    }

    /// 创建新对话
    pub fn create(&mut self, title: impl Into<String>) -> Result<&Conversation, StoreError> {
        let conv = Conversation::new(title);
        let id = conv.id;
        self.conversations.insert(id, conv);
        self.save_index()?;
        Ok(self.conversations.get(&id).unwrap())
    }

    /// 使用指定 ID 创建新对话。
    pub fn create_with_id(
        &mut self,
        id: Uuid,
        title: impl Into<String>,
    ) -> Result<&Conversation, StoreError> {
        if self.conversations.contains_key(&id) {
            return Err(StoreError::AlreadyExists(id));
        }

        let now = chrono::Utc::now();
        let conv = Conversation {
            id,
            title: title.into(),
            created_at: now,
            updated_at: now,
            messages: Vec::new(),
            metadata: Default::default(),
        };
        self.conversations.insert(id, conv);
        self.save_index()?;
        Ok(self.conversations.get(&id).unwrap())
    }

    /// 追加消息到对话，并同步刷新对话文件和索引。
    pub fn append_message(&mut self, conv_id: Uuid, message: Message) -> Result<(), StoreError> {
        let conv = self
            .conversations
            .get_mut(&conv_id)
            .ok_or(StoreError::NotFound(conv_id))?;
        conv.push_message(message);
        self.save_conversation(conv_id)?;
        self.save_index()?;
        Ok(())
    }

    /// 重命名对话，并持久化对话文件和索引。
    pub fn rename(&mut self, conv_id: Uuid, title: impl Into<String>) -> Result<(), StoreError> {
        let conv = self
            .conversations
            .get_mut(&conv_id)
            .ok_or(StoreError::NotFound(conv_id))?;
        conv.title = title.into();
        conv.updated_at = chrono::Utc::now();
        self.save_conversation(conv_id)?;
        self.save_index()?;
        Ok(())
    }

    /// 更新对话绑定的工作目录，并持久化对话文件和索引。
    pub fn set_working_directory(
        &mut self,
        conv_id: Uuid,
        working_directory: impl Into<String>,
    ) -> Result<(), StoreError> {
        let conv = self
            .conversations
            .get_mut(&conv_id)
            .ok_or(StoreError::NotFound(conv_id))?;
        conv.metadata.working_directory = Some(working_directory.into());
        conv.updated_at = chrono::Utc::now();
        self.save_conversation(conv_id)?;
        self.save_index()?;
        Ok(())
    }

    /// 获取对话
    pub fn get(&self, conv_id: Uuid) -> Option<&Conversation> {
        self.conversations.get(&conv_id)
    }

    /// 获取对话（可变引用）
    pub fn get_mut(&mut self, conv_id: Uuid) -> Option<&mut Conversation> {
        self.conversations.get_mut(&conv_id)
    }

    /// 删除对话
    pub fn delete(&mut self, conv_id: Uuid) -> Result<(), StoreError> {
        self.conversations.remove(&conv_id);
        // 删除对话文件
        let file_path = self.conversation_path(conv_id);
        if file_path.exists() {
            fs::remove_file(&file_path).map_err(|e| StoreError::Write {
                path: file_path,
                source: e,
            })?;
        }
        self.save_index()?;
        Ok(())
    }

    /// 列出所有对话摘要
    pub fn list_summaries(&self) -> Vec<ConversationSummary> {
        let mut summaries: Vec<_> = self
            .conversations
            .values()
            .map(|c| c.to_summary())
            .collect();
        summaries.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        summaries
    }

    /// 统计自某时间点以来更新过的对话数（排除当前对话）
    pub fn count_updated_since(
        &self,
        since: chrono::DateTime<chrono::Utc>,
        exclude_id: Option<uuid::Uuid>,
    ) -> usize {
        self.conversations
            .values()
            .filter(|c| c.updated_at > since)
            .filter(|c| exclude_id.map_or(true, |id| c.id != id))
            .count()
    }

    /// 从磁盘加载指定对话
    pub fn load_conversation(&mut self, conv_id: Uuid) -> Result<&Conversation, StoreError> {
        if self.conversations.contains_key(&conv_id) {
            return Ok(self.conversations.get(&conv_id).unwrap());
        }

        let file_path = self.conversation_path(conv_id);
        if !file_path.exists() {
            return Err(StoreError::NotFound(conv_id));
        }

        let content = fs::read_to_string(&file_path).map_err(|e| StoreError::Read {
            path: file_path.clone(),
            source: e,
        })?;

        let conv: Conversation =
            serde_json::from_str(&content).map_err(|e| StoreError::Deserialize {
                path: file_path,
                source: e,
            })?;

        self.conversations.insert(conv_id, conv);
        Ok(self.conversations.get(&conv_id).unwrap())
    }

    /// 基于已有对话创建分支（截断消息到指定索引，生成新 UUID）
    pub fn branch(
        &mut self,
        original_id: Uuid,
        message_index: usize,
    ) -> Result<&Conversation, StoreError> {
        let original = self
            .conversations
            .get(&original_id)
            .ok_or(StoreError::NotFound(original_id))?;

        let truncated: Vec<Message> = original
            .messages
            .iter()
            .take(message_index + 1)
            .cloned()
            .collect();

        let new_title = format!("{} (分支)", original.title);
        let now = chrono::Utc::now();
        let branch = Conversation {
            id: Uuid::new_v4(),
            title: new_title,
            created_at: now,
            updated_at: now,
            messages: truncated,
            metadata: original.metadata.clone(),
        };

        let id = branch.id;
        self.conversations.insert(id, branch);
        self.save_index()?;
        self.save_conversation(id)?;
        Ok(self.conversations.get(&id).unwrap())
    }

    /// 保存对话到磁盘
    fn save_conversation(&self, conv_id: Uuid) -> Result<(), StoreError> {
        let conv = self
            .conversations
            .get(&conv_id)
            .ok_or(StoreError::NotFound(conv_id))?;
        let file_path = self.conversation_path(conv_id);

        fs::create_dir_all(&self.data_dir).map_err(|e| StoreError::Write {
            path: self.data_dir.clone(),
            source: e,
        })?;

        let json =
            serde_json::to_string_pretty(conv).map_err(|e| StoreError::Serialize { source: e })?;

        atomic_write(&file_path, &json).map_err(|e| StoreError::Write {
            path: file_path,
            source: e,
        })?;

        debug!("对话已保存：{} ({})", conv.title, conv_id);
        Ok(())
    }

    /// 对话文件路径
    fn conversation_path(&self, conv_id: Uuid) -> PathBuf {
        self.data_dir.join(format!("{conv_id}.json"))
    }
}

/// 存储操作错误
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// 对话不存在
    #[error("对话不存在：{0}")]
    NotFound(Uuid),

    /// 对话已存在
    #[error("对话已存在：{0}")]
    AlreadyExists(Uuid),

    /// 文件读取错误
    #[error("读取文件失败：{path} —— {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    /// 文件写入错误
    #[error("写入文件失败：{path} —— {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    /// 序列化错误
    #[error("序列化失败：{source}")]
    Serialize { source: serde_json::Error },

    /// 反序列化错误
    #[error("反序列化失败：{path} —— {source}")]
    Deserialize {
        path: PathBuf,
        source: serde_json::Error,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn temp_store() -> (TempDir, ConversationStore) {
        let tmp = TempDir::new().expect("创建临时目录失败");
        let store = ConversationStore::new(tmp.path().to_path_buf());
        (tmp, store)
    }

    #[test]
    fn test_create_and_get() {
        let (_tmp, mut store) = temp_store();
        let conv = store.create("测试对话").expect("创建失败");
        assert_eq!(conv.title, "测试对话");
        assert_eq!(conv.message_count(), 0);
    }

    #[test]
    fn test_create_with_id_and_append() {
        let (_tmp, mut store) = temp_store();
        let id = Uuid::new_v4();

        let conv = store.create_with_id(id, "指定 ID").expect("创建失败");
        assert_eq!(conv.id, id);

        store
            .append_message(id, Message::user("Hello"))
            .expect("追加失败");

        let conv = store.get(id).expect("获取失败");
        assert_eq!(conv.message_count(), 1);
        assert_eq!(conv.title, "指定 ID");
    }

    #[test]
    fn test_append_message() {
        let (_tmp, mut store) = temp_store();
        let conv = store.create("测试").expect("创建失败");
        let id = conv.id;

        store
            .append_message(id, Message::user("Hello"))
            .expect("追加失败");
        store
            .append_message(id, Message::assistant_text("Hi!"))
            .expect("追加失败");

        let conv = store.get(id).expect("获取失败");
        assert_eq!(conv.message_count(), 2);
    }

    #[test]
    fn test_append_message_updates_index() {
        let (_tmp, mut store) = temp_store();
        let conv = store.create("测试").expect("创建失败");
        let id = conv.id;

        store
            .append_message(id, Message::user("Hello"))
            .expect("追加失败");

        let summaries = store.load_index().expect("读取索引失败");
        let summary = summaries.iter().find(|s| s.id == id).expect("摘要不存在");
        assert_eq!(summary.message_count, 1);
    }

    #[test]
    fn test_rename_persists() {
        let (tmp, mut store) = temp_store();
        let conv = store.create("旧标题").expect("创建失败");
        let id = conv.id;

        store.rename(id, "新标题").expect("重命名失败");

        let mut reloaded = ConversationStore::new(tmp.path().to_path_buf());
        reloaded.load_all().expect("加载失败");
        let conv = reloaded.get(id).expect("对话不存在");
        assert_eq!(conv.title, "新标题");

        let summaries = reloaded.load_index().expect("读取索引失败");
        let summary = summaries.iter().find(|s| s.id == id).expect("摘要不存在");
        assert_eq!(summary.title, "新标题");
    }

    #[test]
    fn test_working_directory_persists() {
        let (tmp, mut store) = temp_store();
        let conv = store.create("测试").expect("创建失败");
        let id = conv.id;
        let workspace = tmp.path().join("workspace");
        let workspace_str = workspace.display().to_string();

        store
            .set_working_directory(id, workspace_str.clone())
            .expect("保存工作目录失败");

        let mut reloaded = ConversationStore::new(tmp.path().to_path_buf());
        reloaded.load_all().expect("加载失败");
        let conv = reloaded.get(id).expect("对话不存在");
        assert_eq!(
            conv.metadata.working_directory.as_deref(),
            Some(workspace_str.as_str())
        );
    }

    #[test]
    fn test_delete() {
        let (_tmp, mut store) = temp_store();
        let conv = store.create("测试").expect("创建失败");
        let id = conv.id;

        store.delete(id).expect("删除失败");
        assert!(store.get(id).is_none());
    }

    #[test]
    fn test_list_summaries() {
        let (_tmp, mut store) = temp_store();
        store.create("对话 1").expect("创建失败");
        store.create("对话 2").expect("创建失败");

        let summaries = store.list_summaries();
        assert_eq!(summaries.len(), 2);
    }
}
