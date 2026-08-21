/* Zen Sticky — constants & seed data */
window.Zen = window.Zen || {};

Zen.STORAGE_LS_KEY = 'compact_zen_sticky_v26_todo_context_menu';
Zen.IDB_NAME = 'zen_sticky_db';
Zen.IDB_VERSION = 1;
Zen.BACKUP_VERSION = 'zen_sticky_backup_v2';

Zen.PALETTES = [
  { id: 'pure_white', name: '极简白', tabColor: '#94a3b8', bg: '#ffffff', border: '#e2e8f0', text: '#1e293b' },
  { id: 'warm_paper', name: '暖阳纸', tabColor: '#fbbf24', bg: '#fffdf5', border: '#fef3c7', text: '#451a03' },
  { id: 'ice_blue', name: '静谧蓝', tabColor: '#60a5fa', bg: '#f4f8ff', border: '#dbeafe', text: '#1e3a8a' },
  { id: 'mint_green', name: '浅薄荷', tabColor: '#34d399', bg: '#f2fcf6', border: '#d1fae5', text: '#064e3b' },
  { id: 'lavender', name: '浅薰紫', tabColor: '#a78bfa', bg: '#f8f5ff', border: '#ede9fe', text: '#3b0764' },
  { id: 'dark_zen', name: '暗夜黑', tabColor: '#475569', bg: '#1e293b', border: '#334155', text: '#f8fafc', isDark: true },
  { id: 'rose_secret', name: '隐私红', tabColor: '#f43f5e', bg: '#fff7f8', border: '#fecdd3', text: '#881337' }
];

Zen.TYPE_META = {
  todo: { label: '待办', icon: '☑️', short: '待办' },
  timeline: { label: '时间轴', icon: '🔵', short: '时间' },
  normal: { label: '记事', icon: '🟢', short: '记事' },
  secret: { label: '私密', icon: '🔒', short: '私密' }
};

/** Only these types can be created from the new-tab drawer */
Zen.CREATABLE_TYPES = ['todo', 'normal'];
/** At most one category of each of these types */
Zen.UNIQUE_TYPES = ['timeline', 'secret'];

Zen.getIsoDatetime = function getIsoDatetime(offsetDays = 0, hour = 18, minute = 0) {
  const d = new Date();
  d.setDate(d.getDate() + offsetDays);
  d.setHours(hour, minute, 0, 0);
  const pad = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
};

Zen.getTodayIso = function getTodayIso() {
  return Zen.getIsoDatetime(0, 18, 0);
};

Zen.getThisWeekIso = function getThisWeekIso() {
  const now = new Date();
  const day = now.getDay();
  const diffToSunday = day === 0 ? 0 : 7 - day;
  return Zen.getIsoDatetime(Math.max(1, diffToSunday), 18, 0);
};

Zen.getThisMonthIso = function getThisMonthIso() {
  const now = new Date();
  const lastDay = new Date(now.getFullYear(), now.getMonth() + 1, 0);
  const pad = (n) => String(n).padStart(2, '0');
  return `${lastDay.getFullYear()}-${pad(lastDay.getMonth() + 1)}-${pad(lastDay.getDate())}T18:00`;
};

Zen.getTimeBucketPresets = function getTimeBucketPresets() {
  const now = new Date();
  const dayOfWeek = now.getDay();
  const diffToSunday = dayOfWeek === 0 ? 0 : 7 - dayOfWeek;
  const daysToNextWeek = diffToSunday + 4;
  const lastDayThisMonth = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
  const daysToThisMonthEnd = Math.max(1, lastDayThisMonth - now.getDate());
  const daysToNextMonth = daysToThisMonthEnd + 15;

  return [
    { label: '今天', iso: Zen.getIsoDatetime(0, 18, 0), theme: 'blue' },
    { label: '明天', iso: Zen.getIsoDatetime(1, 18, 0), theme: 'blue' },
    { label: '后天', iso: Zen.getIsoDatetime(2, 18, 0), theme: 'blue' },
    { label: '本周', iso: Zen.getIsoDatetime(Math.max(1, diffToSunday), 18, 0), theme: 'purple' },
    { label: '下周', iso: Zen.getIsoDatetime(daysToNextWeek, 18, 0), theme: 'purple' },
    { label: '本月', iso: Zen.getIsoDatetime(daysToThisMonthEnd, 18, 0), theme: 'amber' },
    { label: '下月', iso: Zen.getIsoDatetime(daysToNextMonth, 18, 0), theme: 'amber' },
    { label: '待定', iso: '', theme: 'rose' }
  ];
};

Zen.renderTimeBucketChipsHtml = function renderTimeBucketChipsHtml() {
  return Zen.getTimeBucketPresets().map((p) => {
    let bgClass = 'bg-slate-100 text-slate-700 hover:bg-slate-200';
    if (p.theme === 'blue') bgClass = 'bg-blue-50 text-blue-700 hover:bg-blue-100';
    else if (p.theme === 'purple') bgClass = 'bg-purple-50 text-purple-700 hover:bg-purple-100';
    else if (p.theme === 'amber') bgClass = 'bg-amber-50 text-amber-700 hover:bg-amber-100';
    else if (p.theme === 'rose') bgClass = 'bg-rose-50 text-rose-600 hover:bg-rose-100';
    return `<button type="button" class="chip-bucket px-1.5 py-0.5 rounded ${bgClass} font-medium transition-all" data-iso="${p.iso}">${p.label}</button>`;
  }).join('');
};

Zen.SEED_CATEGORIES = function seedCategories() {
  return [
    {
      id: 'zen-cat-1',
      type: 'todo',
      name: '工作待办',
      tabColor: '#a78bfa',
      theme: Zen.PALETTES[4],
      isCompletedCollapsed: false,
      todoItems: [
        {
          id: 'td1',
          text: '向**部门主管**汇报~大客户跟进情况~与下阶段业务规划',
          dueDatetime: Zen.getIsoDatetime(0, 18, 0),
          completed: false,
          isPinned: true,
          subtasks: [
            { id: 'st1', text: '汇总三季度大客户签约与回款数据', completed: true },
            { id: 'st2', text: '起草 Q4 重点拓展客户名录与策略 PPT', completed: false },
            { id: 'st3', text: '同步市场部与设计团队物料排期', completed: false }
          ]
        },
        { id: 'td2', text: '约见*江中地产雷总*确认~楼盘广告设计方案~', dueDatetime: Zen.getIsoDatetime(0, 14, 30), completed: false },
        { id: 'td3', text: '大区经理**老客户维护**知识培训与~视频答疑~ (重点考核)', dueDatetime: Zen.getIsoDatetime(1, 10, 0), completed: false },
        { id: 'td4', text: '已完成：复盘上周各大客户经理转化率与合同回款进度', dueDatetime: Zen.getIsoDatetime(-1, 12, 30), completed: true },
        { id: 'td5', text: '本周团队~绩效方案~初步草拟并组织各小组讨论', dueDatetime: Zen.getIsoDatetime(3, 16, 0), completed: false },
        { id: 'td6', text: '梳理待分配的*潜在合作商*名单 (待定排期)', dueDatetime: '', completed: false }
      ]
    },
    {
      id: 'zen-cat-2',
      type: 'todo',
      name: '生活杂事',
      tabColor: '#fbbf24',
      theme: Zen.PALETTES[1],
      isCompletedCollapsed: false,
      todoItems: [
        {
          id: 'td7',
          text: '购买父母**体检套餐**并预约~专家门诊~',
          dueDatetime: Zen.getIsoDatetime(0, 19, 30),
          completed: false,
          isPinned: true,
          subtasks: [
            { id: 'st4', text: '对比三甲医院与专业体检机构项目', completed: true },
            { id: 'st5', text: '电话确认心血管与胃肠镜专科号源', completed: false }
          ]
        },
        { id: 'td8', text: '预约周末汽车*年检与常规保养*', dueDatetime: Zen.getIsoDatetime(1, 9, 0), completed: false },
        { id: 'td9', text: '本月末交纳~下季度物业费~与停车费', dueDatetime: Zen.getIsoDatetime(8, 12, 0), completed: false },
        { id: 'td10', text: '整理书房闲置数码产品 (待定)', dueDatetime: '', completed: false }
      ]
    },
    {
      id: 'zen-cat-3',
      type: 'timeline',
      name: '日程时间轴',
      tabColor: '#60a5fa',
      theme: Zen.PALETTES[2],
      timelineCategoryScope: 'all',
      timelinePeriodScope: 'day',
      todoItems: []
    },
    {
      id: 'zen-cat-4',
      type: 'normal',
      name: '工作笔记',
      tabColor: '#34d399',
      theme: Zen.PALETTES[3],
      memoHtml: `<h2>💡 工作笔记</h2><p>支持即时 Markdown 快捷排版与划词格式栏：</p><ul><li>输入 <b># </b> + 空格 ➔ 大标题</li><li>输入 <b>- </b> + 空格 ➔ 无序列表</li><li>输入 <b>**文字**</b> ➔ 粗体</li><li>按 <b>Ctrl + V</b> ➔ 粘贴截图</li></ul><blockquote class="mt-2">✨ 选中任意文字即可唤起浮动快捷工具栏。</blockquote>`
    },
    {
      id: 'zen-cat-5',
      type: 'secret',
      name: '私密备忘',
      tabColor: '#f43f5e',
      theme: Zen.PALETTES[6],
      password: '1234',
      memoHtml: `<h2>🔒 私人私密备忘</h2><p>此便签仅您本人可见，支持即时 Markdown 记事：</p><ul><li>重要账号 / 备用密码备忘</li><li>个人私密随笔与心得</li><li>私密工作计划</li></ul><blockquote class="mt-2">✨ 点击右上角“立即锁定”或切换离开便签即可自动加锁防窥。</blockquote>`
    }
  ];
};
