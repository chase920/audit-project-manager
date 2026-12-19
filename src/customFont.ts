const DB_NAME = "audit-project-manager-preferences";
const STORE_NAME = "fonts";
const FONT_KEY = "active";

function openFontDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains(STORE_NAME)) {
        request.result.createObjectStore(STORE_NAME);
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("无法打开字体设置存储"));
  });
}

export async function saveCustomFont(file: File): Promise<void> {
  const db = await openFontDatabase();
  await new Promise<void>((resolve, reject) => {
    const transaction = db.transaction(STORE_NAME, "readwrite");
    transaction.objectStore(STORE_NAME).put({ blob: file, name: file.name }, FONT_KEY);
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error ?? new Error("字体保存失败"));
    transaction.onabort = () => reject(transaction.error ?? new Error("字体保存已取消"));
  });
  db.close();
}

export async function loadCustomFont(): Promise<{ blob: Blob; name: string } | null> {
  const db = await openFontDatabase();
  const value = await new Promise<{ blob: Blob; name: string } | undefined>((resolve, reject) => {
    const request = db.transaction(STORE_NAME, "readonly").objectStore(STORE_NAME).get(FONT_KEY);
    request.onsuccess = () => resolve(request.result as { blob: Blob; name: string } | undefined);
    request.onerror = () => reject(request.error ?? new Error("字体读取失败"));
  });
  db.close();
  return value?.blob instanceof Blob && typeof value.name === "string" ? value : null;
}

export async function clearCustomFont(): Promise<void> {
  const db = await openFontDatabase();
  await new Promise<void>((resolve, reject) => {
    const transaction = db.transaction(STORE_NAME, "readwrite");
    transaction.objectStore(STORE_NAME).delete(FONT_KEY);
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error ?? new Error("字体删除失败"));
  });
  db.close();
}
