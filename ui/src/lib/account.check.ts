// node --experimental-strip-types src/lib/account.check.ts
import { sameAccount } from './account.ts';

const ok = (v: boolean) => {
	if (!v) throw new Error('sameAccount');
};

const me = { signedIn: true, name: 'A', handle: '@a', channelId: 'c1', thumbnail: 'x' };
ok(sameAccount(me, { ...me, thumbnail: 'y', email: null }));
ok(!sameAccount(me, { ...me, channelId: 'c2' }));
ok(!sameAccount(me, { signedIn: false }));
ok(!sameAccount({ signedIn: false }, me));
ok(!sameAccount(null, me));
ok(!sameAccount({ ...me, selectionRequired: true }, me));
console.log('ok');
