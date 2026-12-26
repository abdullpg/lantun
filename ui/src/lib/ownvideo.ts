// The user's own window video, kept whole in IndexedDB: a file picked from disk can't be opened
// again by path, and local storage is far too small for one.

export const OWN_MAX = 200e6;

function store<T>(mode: IDBTransactionMode, run: (files: IDBObjectStore) => IDBRequest<T>): Promise<T> {
	return new Promise((resolve, reject) => {
		const open = indexedDB.open('rain', 1);
		open.onupgradeneeded = () => open.result.createObjectStore('files');
		open.onerror = () => reject(open.error);
		open.onsuccess = () => {
			const db = open.result;
			const tx = db.transaction('files', mode);
			const request = run(tx.objectStore('files'));
			tx.oncomplete = () => (db.close(), resolve(request.result));
			tx.onabort = () => (db.close(), reject(tx.error));
		};
	});
}

export const saveOwnVideo = (file: Blob) => store('readwrite', (files) => files.put(file, 'video'));
export const loadOwnVideo = () => store<Blob | undefined>('readonly', (files) => files.get('video')).then((b) => b ?? null);
