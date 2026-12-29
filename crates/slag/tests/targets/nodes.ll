target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%dx.types.NodeRecordHandle = type { i8* }
%struct.Tile_0 = type { [2 x i32], i32, [6 x float] }
%struct.Work_0 = type { [3 x i32], [2 x %struct.Tile_0], i32, i16 }
%dx.types.NodeRecordInfo = type { i32, i32 }
%dx.types.NodeHandle = type { i8* }
%dx.types.NodeInfo = type { i32, i32 }
%struct.Pair_0 = type { float, float }

@shared = addrspace(3) global [4 x i32] undef, align 4

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32, %dx.types.NodeRecordHandle, %dx.types.NodeRecordInfo) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32, %dx.types.NodeHandle, %dx.types.NodeInfo) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.groupId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: nounwind readnone
declare %struct.Work_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Work_0(i32, %dx.types.NodeRecordHandle, i32) #0

; Function Attrs: nounwind
declare %dx.types.NodeRecordHandle @dx.op.allocateNodeOutputRecords(i32, %dx.types.NodeHandle, i32, i1) #1

; Function Attrs: nounwind readnone
declare %struct.Tile_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Tile_0(i32, %dx.types.NodeRecordHandle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.outputComplete(i32, %dx.types.NodeRecordHandle) #1

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrierByMemoryType(i32, i32, i32) #2

; Function Attrs: nounwind readnone
declare %struct.Pair_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Pair_0(i32, %dx.types.NodeRecordHandle, i32) #0

define void @spread() {
  %1 = call %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32 250, i32 0)  ; CreateNodeInputRecordHandle(MetadataIdx)
  %2 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %1, %dx.types.NodeRecordInfo { i32 97, i32 92 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %3 = call %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32 247, i32 0)  ; CreateNodeOutputHandle(MetadataIdx)
  %4 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %3, %dx.types.NodeInfo { i32 6, i32 36 })  ; AnnotateNodeHandle(node,props)
  %5 = call %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32 247, i32 1)  ; CreateNodeOutputHandle(MetadataIdx)
  %6 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %5, %dx.types.NodeInfo { i32 6, i32 8 })  ; AnnotateNodeHandle(node,props)
  %7 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %8 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %9 = call i32 @dx.op.groupId.i32(i32 94, i32 0)  ; GroupId(component)
  %10 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %11 = call %struct.Work_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Work_0(i32 239, %dx.types.NodeRecordHandle %2, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %12 = getelementptr %struct.Work_0, %struct.Work_0 addrspace(6)* %11, i32 0, i32 2
  %13 = load i32, i32 addrspace(6)* %12, align 4
  %14 = getelementptr %struct.Work_0, %struct.Work_0 addrspace(6)* %11, i32 0, i32 3
  %15 = load i16, i16 addrspace(6)* %14, align 2
  %16 = and i32 %10, 1
  %17 = getelementptr %struct.Work_0, %struct.Work_0 addrspace(6)* %11, i32 0, i32 1, i32 %16, i32 0, i32 0
  %18 = load i32, i32 addrspace(6)* %17, align 4
  %19 = getelementptr %struct.Work_0, %struct.Work_0 addrspace(6)* %11, i32 0, i32 1, i32 %16, i32 0, i32 1
  %20 = load i32, i32 addrspace(6)* %19, align 4
  %21 = getelementptr %struct.Work_0, %struct.Work_0 addrspace(6)* %11, i32 0, i32 1, i32 %16, i32 1
  %22 = load i32, i32 addrspace(6)* %21, align 4
  %23 = icmp ne i32 %22, 0
  %24 = getelementptr %struct.Work_0, %struct.Work_0 addrspace(6)* %11, i32 0, i32 1, i32 %16, i32 2, i32 3
  %25 = load float, float addrspace(6)* %24, align 4
  %26 = add i32 %18, %7
  %27 = add i32 %20, %8
  %28 = select i1 %23, i32 1, i32 0
  %29 = call %dx.types.NodeRecordHandle @dx.op.allocateNodeOutputRecords(i32 238, %dx.types.NodeHandle %4, i32 %28, i1 true)  ; AllocateNodeOutputRecords(output,numRecords,perThread)
  %30 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %29, %dx.types.NodeRecordInfo { i32 38, i32 36 })  ; AnnotateNodeRecordHandle(noderecord,props)
  br i1 %23, label %31, label %44

; <label>:31                                      ; preds = %0
  %32 = call %struct.Tile_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Tile_0(i32 239, %dx.types.NodeRecordHandle %30, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %33 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 0, i32 0
  store i32 %26, i32 addrspace(6)* %33, align 4
  %34 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 0, i32 1
  store i32 %27, i32 addrspace(6)* %34, align 4
  %35 = icmp ugt i32 %26, 3
  %36 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 1
  %37 = zext i1 %35 to i32
  store i32 %37, i32 addrspace(6)* %36, align 4
  %38 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 2, i32 0
  store float 1.000000e+00, float addrspace(6)* %38, align 4
  %39 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 2, i32 1
  store float 2.000000e+00, float addrspace(6)* %39, align 4
  %40 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 2, i32 2
  store float 3.000000e+00, float addrspace(6)* %40, align 4
  %41 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 2, i32 3
  store float 4.000000e+00, float addrspace(6)* %41, align 4
  %42 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 2, i32 4
  store float 5.000000e+00, float addrspace(6)* %42, align 4
  %43 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %32, i32 0, i32 2, i32 5
  store float 6.000000e+00, float addrspace(6)* %43, align 4
  br label %44

; <label>:44                                      ; preds = %31, %0
  call void @dx.op.outputComplete(i32 241, %dx.types.NodeRecordHandle %30)  ; OutputComplete(output)
  %45 = and i32 %10, 3
  %46 = zext i16 %15 to i32
  %47 = add i32 %13, %46
  %48 = getelementptr [4 x i32], [4 x i32] addrspace(3)* @shared, i32 0, i32 %45
  store i32 %47, i32 addrspace(3)* %48, align 4
  call void @dx.op.barrierByMemoryType(i32 244, i32 2, i32 3)  ; BarrierByMemoryType(MemoryTypeFlags,SemanticFlags)
  %49 = call %dx.types.NodeRecordHandle @dx.op.allocateNodeOutputRecords(i32 238, %dx.types.NodeHandle %6, i32 1, i1 false)  ; AllocateNodeOutputRecords(output,numRecords,perThread)
  %50 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %49, %dx.types.NodeRecordInfo { i32 70, i32 8 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %51 = icmp eq i32 %10, 0
  br i1 %51, label %52, label %61

; <label>:52                                      ; preds = %44
  %53 = call %struct.Pair_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Pair_0(i32 239, %dx.types.NodeRecordHandle %50, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %54 = getelementptr [4 x i32], [4 x i32] addrspace(3)* @shared, i32 0, i32 1
  %55 = load i32, i32 addrspace(3)* %54, align 4
  %56 = uitofp i32 %55 to float
  %57 = fadd fast float %56, %25
  %58 = getelementptr %struct.Pair_0, %struct.Pair_0 addrspace(6)* %53, i32 0, i32 0
  store float %57, float addrspace(6)* %58, align 4
  %59 = uitofp i32 %9 to float
  %60 = getelementptr %struct.Pair_0, %struct.Pair_0 addrspace(6)* %53, i32 0, i32 1
  store float %59, float addrspace(6)* %60, align 4
  br label %61

; <label>:61                                      ; preds = %52, %44
  call void @dx.op.outputComplete(i32 241, %dx.types.NodeRecordHandle %50)  ; OutputComplete(output)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { noduplicate nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.entryPoints = !{!3, !5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 8}
!2 = !{!"lib", i32 6, i32 8}
!3 = !{null, !"", null, null, !4}
!4 = !{i32 0, i64 8388640}
!5 = !{void ()* @spread, !"spread", null, null, !6}
!6 = !{i32 8, i32 15, i32 13, i32 1, i32 23, !7, i32 14, i1 true, i32 15, !8, i32 16, i32 -1, i32 22, !9, i32 20, !10, i32 21, !14, i32 4, !21}
!7 = !{i32 16, i32 0, i32 0}
!8 = !{!"start", i32 2}
!9 = !{i32 16, i32 8, i32 1}
!10 = !{!11}
!11 = !{i32 1, i32 97, i32 2, !12}
!12 = !{i32 0, i32 92, i32 1, !13, i32 2, i32 4}
!13 = !{i32 0, i32 5, i32 3}
!14 = !{!15, !18}
!15 = !{i32 1, i32 6, i32 2, !16, i32 3, i32 8, i32 0, !17}
!16 = !{i32 0, i32 36, i32 2, i32 4}
!17 = !{!"tiles", i32 0}
!18 = !{i32 1, i32 6, i32 2, !19, i32 3, i32 1, i32 0, !20}
!19 = !{i32 0, i32 8, i32 2, i32 4}
!20 = !{!"sum", i32 1}
!21 = !{i32 4, i32 2, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%dx.types.NodeRecordHandle = type { i8* }
%struct.Pair_0 = type { float, float }
%dx.types.NodeRecordInfo = type { i32, i32 }
%dx.types.NodeHandle = type { i8* }
%struct.Tile_0 = type { [2 x i32], i32, [6 x float] }
%dx.types.NodeInfo = type { i32, i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }

@counts = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32, %dx.types.NodeRecordHandle, %dx.types.NodeRecordInfo) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32, %dx.types.NodeHandle, %dx.types.NodeInfo) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadIdInGroup.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare i32 @dx.op.getInputRecordCount(i32, %dx.types.NodeRecordHandle) #1

; Function Attrs: nounwind readnone
declare %struct.Pair_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Pair_0(i32, %dx.types.NodeRecordHandle, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.indexNodeHandle(i32, %dx.types.NodeHandle, i32) #0

; Function Attrs: nounwind readonly
declare i1 @dx.op.nodeOutputIsValid(i32, %dx.types.NodeHandle) #1

; Function Attrs: nounwind
declare %dx.types.NodeRecordHandle @dx.op.allocateNodeOutputRecords(i32, %dx.types.NodeHandle, i32, i1) #2

; Function Attrs: nounwind readnone
declare %struct.Tile_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Tile_0(i32, %dx.types.NodeRecordHandle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.outputComplete(i32, %dx.types.NodeRecordHandle) #2

; Function Attrs: nounwind
declare void @dx.op.incrementOutputCount(i32, %dx.types.NodeHandle, i32, i1) #2

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare i32 @dx.op.atomicBinOp.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #2

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrierByMemoryType(i32, i32, i32) #3

define void @gather() {
  %1 = load %dx.types.Handle, %dx.types.Handle* @counts, align 4
  %2 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %1)  ; CreateHandleForLib(Resource)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %4 = call %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32 250, i32 0)  ; CreateNodeInputRecordHandle(MetadataIdx)
  %5 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %4, %dx.types.NodeRecordInfo { i32 65, i32 8 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %6 = call %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32 247, i32 0)  ; CreateNodeOutputHandle(MetadataIdx)
  %7 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %6, %dx.types.NodeInfo { i32 22, i32 36 })  ; AnnotateNodeHandle(node,props)
  %8 = call %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32 247, i32 1)  ; CreateNodeOutputHandle(MetadataIdx)
  %9 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %8, %dx.types.NodeInfo { i32 26, i32 0 })  ; AnnotateNodeHandle(node,props)
  %10 = call i32 @dx.op.threadIdInGroup.i32(i32 95, i32 0)  ; ThreadIdInGroup(component)
  br label %11

; <label>:11                                      ; preds = %22, %0
  %12 = phi float [ 0.000000e+00, %0 ], [ %31, %22 ]
  %13 = phi i32 [ %10, %0 ], [ %32, %22 ]
  %14 = call i32 @dx.op.getInputRecordCount(i32 242, %dx.types.NodeRecordHandle %5)  ; GetInputRecordCount(input)
  %15 = icmp ult i32 %13, %14
  br i1 %15, label %22, label %16

; <label>:16                                      ; preds = %11
  %17 = fptoui float %12 to i32
  %18 = urem i32 %17, 6
  %19 = call %dx.types.NodeHandle @dx.op.indexNodeHandle(i32 248, %dx.types.NodeHandle %7, i32 %18)  ; IndexNodeHandle(NodeOutputHandle,ArrayIndex)
  %20 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %19, %dx.types.NodeInfo { i32 22, i32 36 })  ; AnnotateNodeHandle(node,props)
  %21 = call i1 @dx.op.nodeOutputIsValid(i32 252, %dx.types.NodeHandle %20)  ; NodeOutputIsValid(output)
  br i1 %21, label %33, label %52

; <label>:22                                      ; preds = %11
  %23 = call %struct.Pair_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Pair_0(i32 239, %dx.types.NodeRecordHandle %5, i32 %13)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %24 = getelementptr %struct.Pair_0, %struct.Pair_0 addrspace(6)* %23, i32 0, i32 0
  %25 = load float, float addrspace(6)* %24, align 4
  %26 = getelementptr %struct.Pair_0, %struct.Pair_0 addrspace(6)* %23, i32 0, i32 1
  %27 = load float, float addrspace(6)* %26, align 4
  %28 = fadd fast float %25, %27
  %29 = load float, float addrspace(6)* %24, align 4
  %30 = fmul fast float %28, %29
  %31 = fadd fast float %12, %30
  %32 = add i32 %13, 8
  br label %11

; <label>:33                                      ; preds = %16
  %34 = fcmp ogt float %12, 4.000000e+00
  %35 = select i1 %34, i32 1, i32 0
  %36 = call %dx.types.NodeRecordHandle @dx.op.allocateNodeOutputRecords(i32 238, %dx.types.NodeHandle %20, i32 %35, i1 true)  ; AllocateNodeOutputRecords(output,numRecords,perThread)
  %37 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %36, %dx.types.NodeRecordInfo { i32 38, i32 36 })  ; AnnotateNodeRecordHandle(noderecord,props)
  br i1 %34, label %38, label %51

; <label>:38                                      ; preds = %33
  %39 = call %struct.Tile_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Tile_0(i32 239, %dx.types.NodeRecordHandle %37, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %40 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 0, i32 0
  store i32 %10, i32 addrspace(6)* %40, align 4
  %41 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 0, i32 1
  store i32 %10, i32 addrspace(6)* %41, align 4
  %42 = icmp ugt i32 %10, 3
  %43 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 1
  %44 = zext i1 %42 to i32
  store i32 %44, i32 addrspace(6)* %43, align 4
  %45 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 2, i32 0
  store float 1.000000e+00, float addrspace(6)* %45, align 4
  %46 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 2, i32 1
  store float 2.000000e+00, float addrspace(6)* %46, align 4
  %47 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 2, i32 2
  store float 3.000000e+00, float addrspace(6)* %47, align 4
  %48 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 2, i32 3
  store float 4.000000e+00, float addrspace(6)* %48, align 4
  %49 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 2, i32 4
  store float 5.000000e+00, float addrspace(6)* %49, align 4
  %50 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %39, i32 0, i32 2, i32 5
  store float 6.000000e+00, float addrspace(6)* %50, align 4
  br label %51

; <label>:51                                      ; preds = %38, %33
  call void @dx.op.outputComplete(i32 241, %dx.types.NodeRecordHandle %37)  ; OutputComplete(output)
  br label %52

; <label>:52                                      ; preds = %51, %16
  %53 = call %dx.types.NodeHandle @dx.op.indexNodeHandle(i32 248, %dx.types.NodeHandle %9, i32 1)  ; IndexNodeHandle(NodeOutputHandle,ArrayIndex)
  %54 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %53, %dx.types.NodeInfo { i32 26, i32 0 })  ; AnnotateNodeHandle(node,props)
  call void @dx.op.incrementOutputCount(i32 240, %dx.types.NodeHandle %54, i32 2, i1 false)  ; IncrementOutputCount(output,count,perThread)
  %55 = urem i32 %10, 3
  %56 = call %dx.types.NodeHandle @dx.op.indexNodeHandle(i32 248, %dx.types.NodeHandle %9, i32 %55)  ; IndexNodeHandle(NodeOutputHandle,ArrayIndex)
  %57 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %56, %dx.types.NodeInfo { i32 26, i32 0 })  ; AnnotateNodeHandle(node,props)
  call void @dx.op.incrementOutputCount(i32 240, %dx.types.NodeHandle %57, i32 1, i1 true)  ; IncrementOutputCount(output,count,perThread)
  %58 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %3, i32 0, i32 0, i32 0, i32 undef, i32 %17)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  call void @dx.op.barrierByMemoryType(i32 244, i32 9, i32 4)  ; BarrierByMemoryType(MemoryTypeFlags,SemanticFlags)
  call void @dx.op.barrierByMemoryType(i32 244, i32 15, i32 0)  ; BarrierByMemoryType(MemoryTypeFlags,SemanticFlags)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }
attributes #3 = { noduplicate nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.entryPoints = !{!7, !9}

!0 = !{!"slag"}
!1 = !{i32 1, i32 8}
!2 = !{!"lib", i32 6, i32 8}
!3 = !{null, !4, null, null}
!4 = !{!5}
!5 = !{i32 0, %"class.RWStructuredBuffer<unsigned int>"* bitcast (%dx.types.Handle* @counts to %"class.RWStructuredBuffer<unsigned int>"*), !"counts", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !6}
!6 = !{i32 1, i32 4}
!7 = !{null, !"", null, !3, !8}
!8 = !{i32 0, i64 8589934608}
!9 = !{void ()* @gather, !"gather", null, null, !10}
!10 = !{i32 8, i32 15, i32 13, i32 2, i32 15, !11, i32 16, i32 -1, i32 20, !12, i32 21, !15, i32 4, !21}
!11 = !{!"sum", i32 1}
!12 = !{!13}
!13 = !{i32 1, i32 65, i32 2, !14, i32 3, i32 16}
!14 = !{i32 0, i32 8, i32 2, i32 4}
!15 = !{!16, !19}
!16 = !{i32 1, i32 22, i32 2, !17, i32 3, i32 4, i32 5, i32 6, i32 6, i1 true, i32 0, !18}
!17 = !{i32 0, i32 36, i32 2, i32 4}
!18 = !{!"next", i32 0}
!19 = !{i32 1, i32 26, i32 3, i32 4, i32 5, i32 3, i32 0, !20}
!20 = !{!"ticks", i32 0}
!21 = !{i32 8, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RWByteAddressBuffer = type { i32 }
%dx.types.NodeRecordHandle = type { i8* }
%struct.Tile_0 = type { [2 x i32], i32, [6 x float] }
%dx.types.NodeRecordInfo = type { i32, i32 }
%dx.types.NodeHandle = type { i8* }
%dx.types.NodeInfo = type { i32, i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }

@bytes = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32, %dx.types.NodeRecordHandle, %dx.types.NodeRecordInfo) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32, %dx.types.NodeHandle, %dx.types.NodeInfo) #0

; Function Attrs: nounwind readnone
declare %struct.Tile_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Tile_0(i32, %dx.types.NodeRecordHandle, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #2

; Function Attrs: nounwind
declare void @dx.op.incrementOutputCount(i32, %dx.types.NodeHandle, i32, i1) #2

define void @tiles() {
  %1 = load %dx.types.Handle, %dx.types.Handle* @bytes, align 4
  %2 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %1)  ; CreateHandleForLib(Resource)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 4107, i32 0 })  ; AnnotateHandle(res,props)
  %4 = call %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32 250, i32 0)  ; CreateNodeInputRecordHandle(MetadataIdx)
  %5 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %4, %dx.types.NodeRecordInfo { i32 33, i32 36 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %6 = call %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32 247, i32 0)  ; CreateNodeOutputHandle(MetadataIdx)
  %7 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %6, %dx.types.NodeInfo { i32 10, i32 0 })  ; AnnotateNodeHandle(node,props)
  %8 = call %struct.Tile_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Tile_0(i32 239, %dx.types.NodeRecordHandle %5, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %9 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %8, i32 0, i32 0, i32 0
  %10 = load i32, i32 addrspace(6)* %9, align 4
  %11 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %8, i32 0, i32 0, i32 1
  %12 = load i32, i32 addrspace(6)* %11, align 4
  %13 = mul i32 %10, 4
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %3, i32 %13, i32 undef, i32 %12, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %14 = getelementptr %struct.Tile_0, %struct.Tile_0 addrspace(6)* %8, i32 0, i32 1
  %15 = load i32, i32 addrspace(6)* %14, align 4
  %16 = icmp ne i32 %15, 0
  %17 = select i1 %16, i32 1, i32 0
  call void @dx.op.incrementOutputCount(i32 240, %dx.types.NodeHandle %7, i32 %17, i1 true)  ; IncrementOutputCount(output,count,perThread)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.entryPoints = !{!6, !8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 8}
!2 = !{!"lib", i32 6, i32 8}
!3 = !{null, !4, null, null}
!4 = !{!5}
!5 = !{i32 0, %struct.RWByteAddressBuffer* bitcast (%dx.types.Handle* @bytes to %struct.RWByteAddressBuffer*), !"bytes", i32 0, i32 1, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!6 = !{null, !"", null, !3, !7}
!7 = !{i32 0, i64 8589934608}
!8 = !{void ()* @tiles, !"tiles", null, null, !9}
!9 = !{i32 8, i32 15, i32 13, i32 3, i32 15, !10, i32 16, i32 -1, i32 20, !11, i32 21, !14, i32 4, !17}
!10 = !{!"tiles", i32 0}
!11 = !{!12}
!12 = !{i32 1, i32 33, i32 2, !13}
!13 = !{i32 0, i32 36, i32 2, i32 4}
!14 = !{!15}
!15 = !{i32 1, i32 10, i32 3, i32 1, i32 0, !16}
!16 = !{!"done", i32 0}
!17 = !{i32 1, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%dx.types.NodeRecordHandle = type { i8* }
%dx.types.NodeRecordInfo = type { i32, i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

@counts = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32, %dx.types.NodeRecordHandle, %dx.types.NodeRecordInfo) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind readonly
declare i32 @dx.op.getInputRecordCount(i32, %dx.types.NodeRecordHandle) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #2

define void @ticks() {
  %1 = load %dx.types.Handle, %dx.types.Handle* @counts, align 4
  %2 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %1)  ; CreateHandleForLib(Resource)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %4 = call %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32 250, i32 0)  ; CreateNodeInputRecordHandle(MetadataIdx)
  %5 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %4, %dx.types.NodeRecordInfo { i32 9, i32 0 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %6 = call i32 @dx.op.getInputRecordCount(i32 242, %dx.types.NodeRecordHandle %5)  ; GetInputRecordCount(input)
  %7 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %3, i32 1, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %8 = extractvalue %dx.types.ResRet.i32 %7, 0
  %9 = add i32 %8, %6
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %3, i32 1, i32 0, i32 %9, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.entryPoints = !{!7, !9}

!0 = !{!"slag"}
!1 = !{i32 1, i32 8}
!2 = !{!"lib", i32 6, i32 8}
!3 = !{null, !4, null, null}
!4 = !{!5}
!5 = !{i32 0, %"class.RWStructuredBuffer<unsigned int>"* bitcast (%dx.types.Handle* @counts to %"class.RWStructuredBuffer<unsigned int>"*), !"counts", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !6}
!6 = !{i32 1, i32 4}
!7 = !{null, !"", null, !3, !8}
!8 = !{i32 0, i64 8589934608}
!9 = !{void ()* @ticks, !"ticks", null, null, !10}
!10 = !{i32 8, i32 15, i32 13, i32 2, i32 15, !11, i32 16, i32 -1, i32 20, !12, i32 4, !14}
!11 = !{!"ticks", i32 0}
!12 = !{!13}
!13 = !{i32 1, i32 9, i32 3, i32 32}
!14 = !{i32 1, i32 1, i32 1}
