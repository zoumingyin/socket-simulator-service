export interface MockRule {
  id?: string;
  method: string;
  path: string;
  statusCode: number;
  delay: number;
  contentType: string;
  response: string;
  description?: string;
}

export interface Service {
  id: string;
  name: string;
  basePath: string;
  /** 自定义监听端口（可选）。设置后该服务的 Mock 接口仅在本端口提供服务，与主端口隔离。 */
  port?: number | null;
  description: string;
  enabled: boolean;
  defaultStatusCode: number;
  defaultResponse: string;
  rules: MockRule[];
  createdAt?: string;
  updatedAt?: string;
}
