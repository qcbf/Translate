(() => {
    'use strict';

    const initialize = () => {
        if (location.href === 'https://dict.youdao.com/') {
            location.replace('https://dict.youdao.com/result?word=.&lang=en');
            return;
        }

        const style = document.createElement('style');
        style.textContent = `
            .feedbackBtn, .small-logo, .footer_container, .top_nav-con,
            .dict_indexes-con, .top-banner-wrap, .promo-ad { display: none !important; }
            #autosuggest-autosuggest__results { pointer-events: none; }
            .search_result-dict, .lang_select-con { width: 100% !important; }
            .input_con-fixed { padding: 0 !important; }
            .search_result.center_container { margin: 0 !important; }
            .fixed-wrap.center_container { margin: auto !important; }
            #searchLayout { min-width: auto !important; }
            .search_page .search_result[data-v-727a0d14] { margin-top: 0 !important; }
            .center_container { width: auto; min-width: auto; }
            .simple { margin-left: 0; }
            .simple .word-exp .trans[data-v-8042e1b4] { font-size: 12px; line-height: inherit; }
            .search_page .input_con-fixed[data-v-727a0d14] { min-width: 0; position: relative !important; }
            .search_page .word-head .phone_con,
            .simple .exam_type[data-v-8042e1b4], .per-phone { margin: 0; }
            .search_page .per-phone, .search_page .word-head .title { margin-bottom: 0; }
            .search_page .trans-container p { margin: 0; }
            .catalogue_author .dict-tabs[data-v-08c0bb43] { margin: 0; height: 16px; }
        `;
        document.head.appendChild(style);

        window.addEventListener('focus', () => {
            const input = document.querySelector('#search_input');
            input?.focus();
            input?.select();
            scrollTo(0, 0);
        });
        window.addEventListener('blur', () => localStorage.removeItem('historyList'));
    };

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', initialize, { once: true });
    } else {
        initialize();
    }
})();
