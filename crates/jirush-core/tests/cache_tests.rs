use jirush_core::cache::LocalCache;
use jirush_core::models::{Issue, IssueStatus, IssueType, Project, StatusCategory};
use tempfile::TempDir;

fn dummy_issue(key: &str, summary: &str) -> Issue {
    Issue {
        id: format!("id-{key}"),
        key: key.to_string(),
        summary: summary.to_string(),
        description: None,
        status: IssueStatus {
            id: "1".into(),
            name: "To Do".into(),
            category: StatusCategory::ToDo,
        },
        priority: None,
        issue_type: IssueType {
            id: "10".into(),
            name: "Task".into(),
            subtask: false,
        },
        assignee: None,
        reporter: None,
        labels: vec![],
        created: None,
        updated: None,
        project_key: Some("JR".into()),
        parent_key: None,
        parent_summary: None,
    }
}

#[test]
fn redb_cache_persists_and_isolates_namespaces() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test-cache.redb");
    let cache = LocalCache::open(&db_path).unwrap();

    let projects = vec![Project {
        id: "1".into(),
        key: "JR".into(),
        name: "Jirush".into(),
        project_type_key: "software".into(),
        style: None,
        avatar_url: None,
    }];
    cache.save_projects("acc1:site1", &projects).unwrap();
    assert_eq!(cache.load_projects("acc1:site1").unwrap().unwrap().len(), 1);
    assert!(cache.load_projects("acc1:site2").unwrap().is_none());

    let issues = vec![dummy_issue("JR-1", "Alpha"), dummy_issue("JR-2", "Beta")];
    cache
        .save_query_issues("acc1:site1", "board:JR", &issues)
        .unwrap();

    let loaded = cache
        .load_query_issues("acc1:site1", "board:JR")
        .unwrap()
        .unwrap();
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded[1].summary, "Beta");

    cache.clear_namespace("acc1:site1").unwrap();
    assert!(cache.load_projects("acc1:site1").unwrap().is_none());
    assert!(
        cache
            .load_query_issues("acc1:site1", "board:JR")
            .unwrap()
            .is_none()
    );
}
