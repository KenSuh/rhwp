// 단독 실행 진입점 — index.html 이 부른다. 창 메시지 API 는 여기서만 켠다(iframe SDK 호스트용).
import { mountStudio } from './main';

mountStudio({ enablePostMessageApi: true });
