use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Project {
    pub name: String,
    pub version: String,
    pub description: String,
    pub cid: String,
    pub author: String,
}

pub struct Catalog {
    file_path: PathBuf,
    pub projects: Vec<Project>,
}

impl Catalog {
    // Load catalog from local JSON file
    pub fn load() -> Self {
        Catalog::load_from(PathBuf::from("oiko_catalog.json"))
    }

    // 与 load 相同的加载逻辑，但允许指定文件路径（测试用，可注入临时路径）
    fn load_from(file_path: PathBuf) -> Self {
        let projects = if file_path.exists() {
            let data = fs::read_to_string(&file_path).unwrap_or_default();
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            Vec::new()
        };

        Catalog { file_path, projects }
    }

    // Save catalog to local JSON file
    pub fn save(&self) -> Result<(), String> {
        let data = serde_json::to_string_pretty(&self.projects)
            .map_err(|e| format!("Failed to serialize catalog: {}", e))?;
        
        fs::write(&self.file_path, data)
            .map_err(|e| format!("Failed to write catalog file: {}", e))?;
        
        Ok(())
    }

    // Add a new project to the catalog
    pub fn add_project(&mut self, project: Project) -> Result<(), String> {
        // Prevent duplicate project names
        if self.projects.iter().any(|p| p.name == project.name) {
            return Err(format!("Project '{}' already exists. Use 'update' to change it.", project.name));
        }
        self.projects.push(project);
        self.save()
    }

    // Remove a project from the catalog
    pub fn remove_project(&mut self, name: &str) -> Result<(), String> {
        let initial_len = self.projects.len();
        self.projects.retain(|p| p.name != name);
        
        if self.projects.len() == initial_len {
            return Err(format!("Project '{}' not found in catalog.", name));
        }
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    // 每个测试一个独立临时文件，避免并行测试互相踩踏，也不碰真实的 oiko_catalog.json
    fn temp_catalog_path(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "oiko_catalog_test_{}_{}_{}.json",
            tag,
            std::process::id(),
            n
        ))
    }

    fn sample_project(name: &str) -> Project {
        Project {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            description: "a test project".to_string(),
            cid: "QmTest123".to_string(),
            author: "tester".to_string(),
        }
    }

    fn empty_catalog(path: PathBuf) -> Catalog {
        Catalog { file_path: path, projects: Vec::new() }
    }

    #[test]
    fn load_missing_file_returns_empty_catalog() {
        let cat = Catalog::load_from(temp_catalog_path("missing"));
        assert!(cat.projects.is_empty());
    }

    #[test]
    fn add_project_persists_to_disk() {
        let path = temp_catalog_path("add");
        let mut cat = empty_catalog(path.clone());
        assert!(cat.add_project(sample_project("alpha")).is_ok());
        assert_eq!(cat.projects.len(), 1);

        // 重新从文件加载，确认真的落盘了
        let reloaded = Catalog::load_from(path.clone());
        assert_eq!(reloaded.projects.len(), 1);
        assert_eq!(reloaded.projects[0].name, "alpha");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn add_project_rejects_duplicate_name() {
        let path = temp_catalog_path("dup");
        let mut cat = empty_catalog(path.clone());
        cat.add_project(sample_project("alpha")).unwrap();
        let err = cat.add_project(sample_project("alpha")).unwrap_err();
        assert!(err.contains("already exists"), "unexpected error: {}", err);
        assert_eq!(cat.projects.len(), 1); // 没被塞进去
        let _ = fs::remove_file(path);
    }

    #[test]
    fn remove_project_works_and_persists() {
        let path = temp_catalog_path("remove");
        let mut cat = empty_catalog(path.clone());
        cat.add_project(sample_project("alpha")).unwrap();
        cat.add_project(sample_project("beta")).unwrap();

        assert!(cat.remove_project("alpha").is_ok());
        assert_eq!(cat.projects.len(), 1);

        let reloaded = Catalog::load_from(path.clone());
        assert_eq!(reloaded.projects.len(), 1);
        assert_eq!(reloaded.projects[0].name, "beta");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn remove_missing_project_returns_error() {
        let path = temp_catalog_path("removemiss");
        let mut cat = empty_catalog(path.clone());
        cat.add_project(sample_project("alpha")).unwrap();
        let err = cat.remove_project("ghost").unwrap_err();
        assert!(err.contains("not found"), "unexpected error: {}", err);
        assert_eq!(cat.projects.len(), 1);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn save_load_round_trip_keeps_all_fields() {
        let path = temp_catalog_path("roundtrip");
        let mut cat = empty_catalog(path.clone());
        let p = sample_project("roundy");
        cat.add_project(p.clone()).unwrap();

        let reloaded = Catalog::load_from(path.clone());
        let got = &reloaded.projects[0];
        assert_eq!(got.name, p.name);
        assert_eq!(got.version, p.version);
        assert_eq!(got.description, p.description);
        assert_eq!(got.cid, p.cid);
        assert_eq!(got.author, p.author);
        let _ = fs::remove_file(path);
    }
}