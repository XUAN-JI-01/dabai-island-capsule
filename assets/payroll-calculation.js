// MIT, Copyright (c) 2026 小唐的Token and Daozai contributors. See THIRD_PARTY_NOTICES.txt.
const DAY = 86400;
const HOUR = 3600;

function parseTime(text) {
    if (!/^(?:[01][0-9]|2[0-3]):[0-5][0-9]$/.test(text)) return NaN;
    const [hour, minute] = text.split(":").map(Number);
    return hour * HOUR + minute * 60;
}

function weekday(day) {
    return new Date(day * 1000).getUTCDay() || 7;
}

function calendarDay(year, month, day) {
    const last = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
    return Date.UTC(year, month, Math.min(day, last)) / 1000;
}

function workdaysInCycle(day, workdays, settings) {
    const date = new Date(day * 1000);
    const year = date.getUTCFullYear();
    let month = date.getUTCMonth();
    const custom = settings.payroll_cycle === "custom";
    const startDay = custom ? Math.round(Number(settings.cycle_start)) : 1;
    const endDay = custom ? Math.round(Number(settings.cycle_end)) : 31;
    if (day < calendarDay(year, month, startDay)) month--;
    const first = calendarDay(year, month, startDay);
    const endMonth = month + (endDay < startDay ? 1 : 0);
    // 短月把起止日收至月末，两期重合的那一天归新一期。
    const last = Math.min(calendarDay(year, endMonth, endDay), calendarDay(year, month + 1, startDay) - DAY);
    if (day > last) return 0;

    let count = 0;
    for (let cursor = first; cursor <= last; cursor += DAY) {
        if (workdays.includes(weekday(cursor))) count++;
    }
    return count;
}

function paydayFor(today, day) {
    if (!day) return;
    const local = new Date(today * 1000);
    const year = local.getUTCFullYear();
    const month = local.getUTCMonth();
    let target = calendarDay(year, month, day);
    if (target < today) target = calendarDay(year, month + 1, day);
    const date = new Date(target * 1000);
    const days = (target - today) / DAY;
    return {
        dateLabel: `${date.getUTCMonth() + 1}月${date.getUTCDate()}日`,
        countdown: days === 0 ? "今天发薪" : `还有 ${days} 天`
    };
}

function parseBreaks(rows, start, end) {
    const toShiftTime = value => value < start && end >= DAY ? value + DAY : value;
    const breaks = rows.map(row => ({
        from: toShiftTime(parseTime(row.from)),
        to: toShiftTime(parseTime(row.to)),
        paid: row.paid === "true"
    })).sort((a, b) => a.from - b.from);
    const valid = breaks.every(({from, to}, index) =>
        from >= start && from < to && to <= end && (!index || from >= breaks[index - 1].to));
    return valid ? breaks : null;
}

function paidSeconds(from, to, unpaid) {
    const deduction = unpaid.reduce((total, period) =>
        total + Math.max(0, Math.min(to, period.to) - Math.max(from, period.from)), 0);
    return to - from - deduction;
}

function computeState({settings, storage, now, tz}) {
    const lastNotice = typeof storage?.last_notice === "string" ? storage.last_notice : undefined;
    const seconds = Math.floor(now / 1000);
    const offset = tz.offset_minutes * 60;
    const today = Math.floor((seconds + offset) / DAY) * DAY;
    const payday = paydayFor(today, Math.round(Number(settings.payday)));
    const common = {lastNotice, pinnedShow: settings.pinned_show, payday};
    const nextDay = today + DAY - offset;
    const salary = Number(settings.salary);
    if (!(salary > 0)) return {...common, phase: "setup", summary: "请在工资设置中填写月薪"};

    const start = parseTime(settings.start);
    const closing = parseTime(settings.end);
    if (!Number.isFinite(start + closing) || start === closing) {
        return {...common, phase: "invalid", summary: "请设置不同的上班与下班时间"};
    }
    const end = closing < start ? closing + DAY : closing;
    const breaks = parseBreaks(JSON.parse(settings.breaks), start, end);
    if (!breaks) {
        return {...common, phase: "invalid", summary: "请检查工资设置中的休息时段，休息须在班次内且不能重叠"};
    }
    const unpaid = breaks.filter(period => !period.paid);
    const payable = paidSeconds(start, end, unpaid);
    if (payable <= 0) return {...common, phase: "invalid", summary: "每个班次至少需要一段计薪时间"};

    const workdays = settings.days ? settings.days.split(",").map(Number) : [];
    if (workdays.length === 0) return {...common, phase: "invalid", summary: "请在工资设置中选择工作日"};

    // 跨午夜的班次按上班日确定计薪周期。
    const wallSeconds = seconds + offset - today;
    const todayWorks = workdays.includes(weekday(today));
    const yesterdayWorks = workdays.includes(weekday(today - DAY));
    const priorShift = end >= DAY && yesterdayWorks && (!todayWorks || wallSeconds < start);
    const shiftDay = priorShift ? today - DAY : today;
    const shiftOrigin = shiftDay - offset;
    const shiftSeconds = seconds - shiftOrigin;
    const elapsed = Math.min(end, Math.max(start, shiftSeconds));
    const scheduled = priorShift || todayWorks;
    const active = scheduled && shiftSeconds >= start && shiftSeconds < end;
    const done = scheduled && shiftSeconds >= end;
    const rest = active ? breaks.find(period => period.from <= shiftSeconds && shiftSeconds < period.to) : undefined;
    const phase = rest ? (rest.paid ? "paid-break" : "unpaid-break")
        : active ? "working" : done ? "done" : todayWorks ? "before" : "day-off";

    let upcoming = 0;
    while (!workdays.includes(weekday(today + upcoming * DAY)) ||
        today + upcoming * DAY + start <= seconds + offset) {
        upcoming++;
    }
    const nextStart = today + upcoming * DAY + start - offset;
    const shiftsPerCycle = workdaysInCycle(shiftDay, workdays, settings);
    const daily = shiftsPerCycle ? salary / shiftsPerCycle : 0;
    const rate = daily / payable;
    const earned = scheduled ? (done ? daily : rate * paidSeconds(start, elapsed, unpaid)) : 0;
    const level = Math.min(Math.ceil((end - start) / HOUR), Math.floor((elapsed - start) / HOUR) + 1);
    const hourStart = start + (level - 1) * HOUR;
    const hourEarned = rate * paidSeconds(hourStart, elapsed, unpaid);
    const shiftBoundary = active
        ? (breaks.flatMap(period => [period.from, period.to]).find(time => time > shiftSeconds) ?? end) + shiftOrigin
        : Math.min(nextStart, nextDay);
    const nextBoundary = payday ? Math.min(shiftBoundary, nextDay) : shiftBoundary;
    const shiftEnd = shiftOrigin + end;
    const shiftDate = new Date(shiftDay * 1000).toISOString().slice(0, 10);
    const noticeId = `off-${shiftDate}`;
    // 开启或唤醒时也允许补发刚错过的下班提醒，避免隔很久再提示。
    const notice = done && seconds - shiftEnd < 120 && lastNotice !== noticeId
        ? {id: noticeId, title: "下班啦"} : undefined;
    return {
        ...common, phase, seconds, active, done, rest, daily, shiftsPerCycle, payable,
        rate, earned, level, hourEarned, progress: 100 * (elapsed - start) / (end - start),
        shiftStart: shiftOrigin + start, shiftEnd, shiftOrigin, shiftDate, offset,
        breaks, nextStart, nextBoundary,
        notice, lastNotice: notice?.id ?? lastNotice
    };
}
