target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.ByteAddressBuffer = type { i32 }
%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.NodeRecordHandle = type { i8* }
%struct.Request_0 = type { i32 }
%dx.types.NodeRecordInfo = type { i32, i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

@weights = external constant %dx.types.Handle, align 4
@results = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32, %dx.types.NodeRecordHandle, %dx.types.NodeRecordInfo) #0

; Function Attrs: nounwind readnone
declare %struct.Request_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Request_0(i32, %dx.types.NodeRecordHandle, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

define void @run() {
  %1 = load %dx.types.Handle, %dx.types.Handle* @weights, align 4
  %2 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %1)  ; CreateHandleForLib(Resource)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 11, i32 0 })  ; AnnotateHandle(res,props)
  %4 = alloca [4 x float], align 4
  %5 = load %dx.types.Handle, %dx.types.Handle* @results, align 4
  %6 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %5)  ; CreateHandleForLib(Resource)
  %7 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %6, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %8 = call %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32 250, i32 0)  ; CreateNodeInputRecordHandle(MetadataIdx)
  %9 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %8, %dx.types.NodeRecordInfo { i32 33, i32 4 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %10 = call %struct.Request_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Request_0(i32 239, %dx.types.NodeRecordHandle %9, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %11 = getelementptr %struct.Request_0, %struct.Request_0 addrspace(6)* %10, i32 0, i32 0
  %12 = load i32, i32 addrspace(6)* %11, align 4
  %13 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %3, i32 0, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %14 = extractvalue %dx.types.ResRet.f32 %13, 0
  %15 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %3, i32 4, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %16 = extractvalue %dx.types.ResRet.f32 %15, 0
  %17 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %3, i32 8, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %18 = extractvalue %dx.types.ResRet.f32 %17, 0
  %19 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %3, i32 12, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %20 = extractvalue %dx.types.ResRet.f32 %19, 0
  %21 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 0
  store float 0.000000e+00, float* %21, align 4
  %22 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 1
  store float 0.000000e+00, float* %22, align 4
  %23 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 2
  store float 0.000000e+00, float* %23, align 4
  %24 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 3
  store float 0.000000e+00, float* %24, align 4
  br label %25

; <label>:25                                      ; preds = %50, %0
  %26 = phi i32 [ 0, %0 ], [ %51, %50 ]
  %27 = icmp slt i32 %26, 4
  br i1 %27, label %40, label %28

; <label>:28                                      ; preds = %25
  %29 = load float, float* %21, align 4
  %30 = load float, float* %22, align 4
  %31 = load float, float* %23, align 4
  %32 = load float, float* %24, align 4
  %33 = and i32 %12, 3
  %34 = icmp eq i32 %33, 2
  %35 = select i1 %34, float %31, float %32
  %36 = icmp eq i32 %33, 1
  %37 = select i1 %36, float %30, float %35
  %38 = icmp eq i32 %33, 0
  %39 = select i1 %38, float %29, float %37
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %7, i32 %12, i32 0, float %39, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void

; <label>:40                                      ; preds = %25
  %41 = icmp eq i32 %26, 2
  %42 = select i1 %41, float %18, float %20
  %43 = icmp eq i32 %26, 1
  %44 = select i1 %43, float %16, float %42
  %45 = icmp eq i32 %26, 0
  %46 = select i1 %45, float %14, float %44
  br label %47

; <label>:47                                      ; preds = %52, %40
  %48 = phi i32 [ 0, %40 ], [ %63, %52 ]
  %49 = icmp slt i32 %48, 4
  br i1 %49, label %52, label %50

; <label>:50                                      ; preds = %47
  %51 = add i32 %26, 1
  br label %25

; <label>:52                                      ; preds = %47
  %53 = mul i32 %48, 16
  %54 = mul i32 %26, 4
  %55 = add i32 %53, %54
  %56 = add i32 64, %55
  %57 = getelementptr [4 x float], [4 x float]* %4, i32 0, i32 %48
  %58 = load float, float* %57, align 4
  %59 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %3, i32 %56, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %60 = extractvalue %dx.types.ResRet.f32 %59, 0
  %61 = fmul fast float %60, %46
  %62 = fadd fast float %58, %61
  store float %62, float* %57, align 4
  %63 = add i32 %48, 1
  br label %47
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.entryPoints = !{!9, !11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 8}
!2 = !{!"lib", i32 6, i32 8}
!3 = !{!4, !6, null, null}
!4 = !{!5}
!5 = !{i32 0, %struct.ByteAddressBuffer* bitcast (%dx.types.Handle* @weights to %struct.ByteAddressBuffer*), !"weights", i32 0, i32 0, i32 1, i32 11, i32 0, null}
!6 = !{!7}
!7 = !{i32 0, %"class.RWStructuredBuffer<float>"* bitcast (%dx.types.Handle* @results to %"class.RWStructuredBuffer<float>"*), !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !8}
!8 = !{i32 1, i32 4}
!9 = !{null, !"", null, !3, !10}
!10 = !{i32 0, i64 8589934608}
!11 = !{void ()* @run, !"run", null, null, !12}
!12 = !{i32 8, i32 15, i32 13, i32 3, i32 15, !13, i32 16, i32 -1, i32 20, !14, i32 4, !17}
!13 = !{!"run", i32 0}
!14 = !{!15}
!15 = !{i32 1, i32 33, i32 2, !16}
!16 = !{i32 0, i32 4, i32 2, i32 4}
!17 = !{i32 1, i32 1, i32 1}
