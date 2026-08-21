import ts from 'typescript-eslint';
import vue from 'eslint-plugin-vue';

export default ts.config(
  {
    ignores: [
      'dist/**',
      'node_modules/**',
      'src-tauri/**',
      // 设计参照，不是构建产物的一部分，不参与 lint
      '原型设计/**',
      'eslint.config.js',
    ],
  },

  ...ts.configs.recommended,
  // 用 essential 而不是 recommended：后者带一大批排版规则
  // （max-attributes-per-line、singleline-html-element-content-newline 等），
  // 那是 Prettier 的职责，两边都管会互相打架。这里只要正确性规则。
  ...vue.configs['flat/essential'],

  {
    files: ['**/*.vue'],
    languageOptions: {
      parserOptions: { parser: ts.parser },
    },
  },

  {
    rules: {
      // 组件名与文件名一致就够了，不强制多单词
      'vue/multi-word-component-names': 'off',

      // v-html 保持为 error，逐处用注释豁免。这个项目刚因为一处未转义的 v-html
      // 出过注入问题，规则关掉就等于放弃了守卫；留着才能逼新增的每一处说明理由。
      'vue/no-v-html': 'error',

      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_' }],

      // 目前全项目 0 处 any，用规则守住这个状态
      '@typescript-eslint/no-explicit-any': 'error',
    },
  }
);
