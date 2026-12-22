use object_store::{ObjectStore, ObjectStoreExt, memory::InMemory, path::Path};
use seashift::storage;
use tokio_stream::StreamExt;
use uuid::Uuid;

#[tokio::test]
async fn put_notice_stores_file_under_operator_prefix() {
    let store = InMemory::new();
    let (operator_id, id) = (Uuid::from_u128(1), Uuid::from_u128(2));

    let key = storage::put_notice(&store, operator_id, id, "PDF", b"%PDF-1.7".to_vec())
        .await
        .unwrap();

    assert_eq!(key, format!("notices/{operator_id}/{id}.pdf"));
    let got = store.get(&Path::from(key)).await.unwrap().bytes().await.unwrap();
    assert_eq!(&got[..], b"%PDF-1.7");
}

#[tokio::test]
async fn put_notice_rejects_unknown_extension() {
    let store = InMemory::new();
    let res = storage::put_notice(&store, Uuid::from_u128(1), Uuid::from_u128(2), "../x", vec![]).await;
    assert!(res.is_err());
    assert!(store.list(None).next().await.is_none());
}
