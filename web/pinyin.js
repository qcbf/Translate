// A Mandarin reading aid for the IPA printed by the English dictionary.
// Keep these syllables explicit: combining initials and finals mechanically
// would create spellings such as "we", "biu", or "shing".
const ipaToPinyin = (() => {
    const finals = 'a e i u o ai ei ao ou an en in ang eng ing ong'.split(' ');
    const rows = {
        '': 'a e yi wu o ai ei ao ou an en yin ang eng ying weng',
        b: 'ba bo bi bu bo bai bei bao bo ban ben bin bang beng bing beng',
        p: 'pa po pi pu po pai pei pao pou pan pen pin pang peng ping peng',
        m: 'ma me mi mu mo mai mei mao mou man men min mang meng ming meng',
        f: 'fa fo fei fu fo fa fei fou fou fan fen fen fang feng feng feng',
        d: 'da de di du duo dai dei dao dou dan den ding dang deng ding dong',
        t: 'ta te ti tu tuo tai tui tao tou tan teng ting tang teng ting tong',
        n: 'na ne ni nu nuo nai nei nao nou nan nen nin nang neng ning nong',
        l: 'la le li lu luo lai lei lao lou lan leng lin lang leng ling long',
        g: 'ga ge ji gu guo gai gei gao gou gan gen jin gang geng jing gong',
        k: 'ka ke qi ku kuo kai ke kao kou kan ken qin kang keng qing kong',
        h: 'ha he xi hu huo hai hei hao hou han hen xin hang heng xing hong',
        z: 'za ze zi zu zuo zai zei zao zou zan zen jin zang zeng jing zong',
        c: 'ca ce ci cu cuo cai cui cao cou can cen qin cang ceng qing cong',
        s: 'sa se si su suo sai sui sao sou san sen xin sang seng xing song',
        zh: 'zha zhe ji zhu zhuo zhai zhei zhao zhou zhan zhen jin zhang zheng jing zhong',
        ch: 'cha che qi chu chuo chai chui chao chou chan chen qin chang cheng qing chong',
        sh: 'sha she xi shu shuo shai shei shao shou shan shen xin shang sheng xing xiong',
        r: 'la re li ru ruo lai rui rao rou ran ren ren rang reng reng rong',
        w: 'wa wo wei wu wo wai wei wo wo wan wen wen wang weng weng weng',
        y: 'ya ye yi you yo ya ye yao you yan yin yin yang ying ying yong',
    };
    for (const key in rows) rows[key] = rows[key].split(' ');

    const vowel = {
        a: 'a', ɑ: 'a', ɒ: 'o', ɔ: 'o', o: 'o', ʌ: 'a',
        ə: 'e', ɜ: 'e', e: 'e', ɛ: 'e', i: 'i', ɪ: 'i', ʊ: 'u', u: 'u',
        æ: 'ai', aɪ: 'ai', aʊ: 'ao', eɪ: 'ei', əʊ: 'ou', oʊ: 'ou',
    };
    const nasal = {
        a: ['an', 'ang'], æ: ['an', 'ang'], ɑ: ['an', 'ang'], ʌ: ['an', 'ang'],
        e: ['en', 'eng'], ə: ['en', 'eng'], ɛ: ['en', 'eng'], ɜ: ['en', 'eng'],
        ɪ: ['in', 'ing'], i: ['in', 'ing'], ɔ: ['ong', 'ong'], ɒ: ['ong', 'ong'],
        ʊ: ['en', 'ong'], u: ['en', 'ong'],
    };
    const initial = {
        p: 'p', b: 'b', t: 't', d: 'd', k: 'k', g: 'g', f: 'f', v: 'w',
        θ: 's', ð: 'z', s: 's', z: 'z', ʃ: 'sh', ʒ: 'r', h: 'h',
        tʃ: 'ch', dʒ: 'zh', tr: 'ch', dr: 'zh', ts: 'c', dz: 'z',
        m: 'm', n: 'n', ŋ: 'n', l: 'l', r: 'r', w: 'w', j: 'y',
    };
    // Mandarin permits few final consonants. Keep any extra release very light.
    const release = {
        b: 'bu', p: 'pu', m: 'mu', f: 'fu', d: 'de', t: 'te', n: 'en', l: 'le',
        g: 'ge', k: 'ke', h: 'he', z: 'zi', c: 'ci', s: 'si', zh: 'zhi', ch: 'chi',
        sh: 'shi', r: 'er', w: 'wu', y: 'yi',
    };

    function tone(syllable, stress) {
        if (!stress) return syllable;
        // Pinyin places the mark on a/e, then o in ou, otherwise the last vowel.
        const index = /a|e|o(?=u)|[iou](?![iou])/.exec(syllable).index;
        const mark = stress === 'ˌ' ? '\u0304' : '\u0300';
        return (syllable.slice(0, index + 1) + mark + syllable.slice(index + 1)).normalize('NFC');
    }

    function word(ipa) {
        const input = ipa.replaceAll('(r)', '').replaceAll('(ə)l', 'l').replaceAll('(ə)', 'ə')
            .replace(/[ːˑ:.\u0329\u0361]/g, '').replace(/ɡ/g, 'g').replace(/ɹ/g, 'r')
            .replace(/ɚ/g, 'ər').replace(/ɝ/g, 'ɜr').replace(/ʧ/g, 'tʃ').replace(/ʤ/g, 'dʒ')
            .replace(/([ʃʒ])n(?![aeiouəɪ])/g, '$1ən');
        const sounds = input.match(/tʃ|dʒ|tr|dr|ts|dz|aɪ|aʊ|eɪ|əʊ|oʊ|./gu) || [];
        const pieces = [];
        let stress = /[ˈˌ]/.test(input) ? '' : 'ˈ';
        let foundVowel = false;
        for (let i = 0; i < sounds.length; i++) {
            const sound = sounds[i];
            if (sound === 'ˈ' || sound === 'ˌ') {
                stress = sound;
                continue;
            }
            const onset = initial[sound] || '';
            if (onset && !vowel[sounds[i + 1]]) {
                const glide = sounds[i + 1] === 'j' && sounds[i + 2] === 'u';
                pieces.push(glide && 'bpm'.includes(onset) ? onset + 'i' : release[onset]);
                continue;
            }
            const nucleus = onset ? sounds[++i] : sound;
            let final = vowel[nucleus];
            if (!final) return '';
            const next = sounds[i + 1];
            const after = sounds[i + 2] === 'ˈ' || sounds[i + 2] === 'ˌ' ? sounds[i + 3] : sounds[i + 2];
            if (nasal[nucleus] && !vowel[after] &&
                (next === 'n' || next === 'ŋ' || (next === 'm' && (after === 'p' || after === 'b')))) {
                final = nasal[nucleus][next === 'ŋ' ? 1 : 0];
                i++;
            }
            let syllable = rows[onset][finals.indexOf(final)];
            // A dark L after the central vowel often sounds closer to a light "er".
            const darkL = nucleus === 'ɜ' && (next === 'l' || (next === 'r' && sounds[i + 2] === 'l'));
            if (!onset && final === 'e' && (darkL || (next === 'r' && !vowel[after]))) {
                syllable = 'er';
                if (!darkL) i++;
            }
            pieces.push(tone(syllable, stress));
            if (nucleus === 'aɪ' && onset === 'f') pieces.push('yi');
            if (darkL) {
                if (onset) pieces.push('er');
                i += next === 'r' ? 2 : 1;
            }
            stress = '';
            foundVowel = true;
        }
        return foundVowel ? pieces.join(' ') : '';
    }

    return function guide(ipa) {
        const text = ipa.trim().replace(/^[/\[]\s*|\s*[/\]]$/g, '');
        if (!text || text.length > 240) return '';
        const variants = text.split(/\s*[;,；，/]\s*/).map(part => {
            const words = part.split(/[\s-]+/).map(word);
            return words.every(Boolean) ? words.join(' · ') : '';
        });
        return variants.every(Boolean) ? variants.join(' / ') : '';
    };
})();
