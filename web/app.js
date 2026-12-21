(() => {
    // Only change presentation. Youdao still handles input, suggestions, lookup and audio.
    function installStyles() {
        const style = document.createElement('style');
        style.id = 'translate-layout';
        style.textContent = `
            html, body, #__nuxt, #__layout, #homeLayout { min-width: 0 !important; }
            html { scrollbar-width: thin; }
            body { margin: 0; }
            .header_container, .top_nav-con, .small-logo, .feedbackBtn,
            .footer_container, .dict_indexes-con, .top-banner-wrap, .promo-ad,
            .index_page .product_container, .index_page .content-bg,
            .index_page .contianer { display: none !important; }
            .center_container, .search_page .lang_select-con,
            .search_page .search_result-dict, #searchLayout {
                min-width: 0 !important;
                width: 100% !important;
                box-sizing: border-box !important;
            }
            .search_input { min-width: 0 !important; }
            #search_input { font-size: 18px !important; }
            .input_con { box-sizing: border-box !important; width: 100% !important; }
            .input_con:focus-within { border-color: #cc343e !important; }
            .index_page .content {
                padding: clamp(24px, 19vh, 140px) 24px 0 !important;
                max-width: 720px;
                margin: 0 auto !important;
            }
            .index_page .logo {
                width: min(48%, 204px) !important;
                height: auto !important;
                margin: 0 auto 28px !important;
            }
            .index_page .input_con {
                height: 60px !important;
                border-width: 2px !important;
                border-radius: 14px !important;
            }
            .index_page .input-content { padding: 0 16px !important; }
            .index_page .split-border { width: 96% !important; }
            .index_page .search_con::after {
                display: block;
                margin: 24px auto 0;
                color: #727781;
                font: 13px/1.8 "Segoe UI", "Microsoft YaHei UI", sans-serif;
                content: "Enter  查询　　Esc  隐藏　　F1  快捷键";
            }
            .search_page .input_con-fixed {
                position: sticky !important;
                top: 0;
                padding: 10px 14px !important;
                box-sizing: border-box;
                transition: none !important;
            }
            .search_page .fixed-wrap, .search_page .search_result {
                max-width: 900px;
                margin: 0 auto !important;
            }
            .search_page .search_result { padding: 12px 16px !important; }
            .search_page .simple { margin-left: 0 !important; }
            .search_page .word-head .title, .search_page .per-phone,
            .search_page .catalogue_author .dict-tabs { margin-bottom: 4px !important; }
            .search_page .word-head .phone_con, .search_page .trans-container p,
            .search_page .simple .exam_type { margin: 4px 0 !important; }
            .ec .word-head .phone_con {
                flex-wrap: wrap;
                gap: 2px 12px;
            }
            .ec .word-head .phone_con .per-phone {
                max-width: 100%;
                height: auto !important;
                box-sizing: border-box;
                margin-right: 0 !important;
                align-items: center;
            }
            .ec .word-head .phonetic[data-translate-pinyin] {
                min-width: 0;
                overflow-wrap: anywhere;
                white-space: normal;
            }
            .phonetic[data-translate-pinyin]::after {
                content: attr(data-translate-pinyin);
                margin-inline-start: 8px;
                color: #89909b;
                font: 400 12px/1.45 "Segoe UI", "Microsoft YaHei UI", sans-serif;
            }
            .ec .word-head .phonetic-speech { flex-shrink: 0; }
            .search_page .simple .word-exp .trans { font-size: 15px !important; line-height: 1.6 !important; }
            .search_page .simple-explain_text { min-width: 0; overflow-wrap: anywhere; }
        `;
        document.head.append(style);
    }

    const hint = '拼音近似读法，四声提示重读，一声提示次重读，其余轻读。请以旁边的原声为准。';
    function updateReadings(block) {
        if (!block) return;
        for (const label of block.querySelectorAll('.per-phone > .phonetic')) {
            const accent = label.previousElementSibling?.textContent.trim();
            const reading = accent === '英' || accent === '美' ? ipaToPinyin(label.textContent) : '';
            // CSS adds the cue without changing the text the website uses for pronunciation.
            if (reading) {
                label.dataset.translatePinyin = reading;
                label.title = hint;
            } else {
                delete label.dataset.translatePinyin;
                if (label.title === hint) label.removeAttribute('title');
            }
        }
    }

    function watchReadings() {
        // Vue can reuse a pronunciation span, or replace the entire entry on the next lookup.
        // Observe text only inside the pronunciation block and structural changes on its path.
        const observer = new MutationObserver(bind);
        function bind() {
            observer.disconnect();
            const block = document.querySelector('.word-head .phone_con');
            updateReadings(block);
            const anchor = block ?? document.querySelector('.search_result-dict')
                ?? document.querySelector('#searchLayout');
            // The home-to-result transition can temporarily remove even the layout.
            const root = anchor ?? document.querySelector('#__layout')
                ?? document.querySelector('#__nuxt') ?? document.body;
            observer.observe(root, { characterData: !!block, childList: true, subtree: !!anchor });
            for (let node = root.parentElement; node && node !== document.documentElement; node = node.parentElement) {
                observer.observe(node, { childList: true });
            }
        }
        bind();
    }

    window.translateFocus = () => {
        const input = document.getElementById('search_input');
        if (!input || document.hidden) return;
        window.scrollTo(0, 0);
        input.focus({ preventScroll: true });
        input.select();
    };

    if (document.head) installStyles();
    else document.addEventListener('DOMContentLoaded', installStyles, { once: true });
    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', watchReadings, { once: true });
    } else {
        watchReadings();
    }

    window.addEventListener('blur', () => {
        try { localStorage.removeItem('historyList'); } catch { /* Storage may be disabled. */ }
    });
})();
